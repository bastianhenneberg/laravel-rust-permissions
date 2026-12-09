//! A refusal of `RequirePermission` is logged at `DEBUG`, with the holder and the permissions the route asks for. Its
//! own binary, as it sets the process's subscriber.

mod common;

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use common::{DELETE_CONTACTS, User, VIEW_CONTACTS};
use laravel::testing::prelude::*;
use laravel_rust_permissions::HasPermissions;

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}

#[laravel::test(app = common::create)]
async fn a_refusal_names_the_holder_and_the_permissions(app: Application) -> laravel::Result<()> {
    let lines = Lines::default();
    let writer = lines.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let ada = User::named("Ada").await?;
    ada.give_permission(&DELETE_CONTACTS).await?;

    app.get("/contacts/both").acting_as(&ada).await.assert_forbidden();
    app.get("/contacts/either").acting_as(&ada).await.assert_ok();

    let refusals: Vec<String> = lines
        .text()
        .lines()
        .filter(|line| line.contains("laravel_rust_permissions"))
        .map(str::to_owned)
        .collect();
    let [refusal] = refusals.as_slice() else {
        panic!("one refusal, not {refusals:#?}");
    };
    assert!(refusal.contains("Refused: the user lacks the permission"), "{refusal}");
    assert!(refusal.contains(&format!("holder={}", ada.id)), "{refusal}");
    assert!(
        refusal.contains(&format!("{:?}", [VIEW_CONTACTS.name(), DELETE_CONTACTS.name()])),
        "{refusal}"
    );
    assert!(refusal.contains("needs_all=true"), "{refusal}");

    Ok(())
}
