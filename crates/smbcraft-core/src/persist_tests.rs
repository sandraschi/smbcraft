//! Two programs on one database: the second writer is refused instead of
//! erasing the first one's work, and a database that cannot be read is left
//! as it is.

use crate::error::SmbError;
use crate::{db, SmbEngine};
use std::path::PathBuf;

fn temp_db(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "smbcraft_persist_{tag}_{}.db",
        uuid::Uuid::new_v4().simple()
    ))
}

fn title_on_disk(path: &std::path::Path) -> Result<String, SmbError> {
    Ok(db::load_from_db(path)?
        .map(|ws| ws.title)
        .unwrap_or_default())
}

#[test]
fn second_writer_is_refused_and_first_writers_data_stays() -> Result<(), SmbError> {
    let path = temp_db("two_writers");
    let mut app = SmbEngine::open_or_seed(&path)?;
    let mut agent = SmbEngine::open_or_seed(&path)?;

    app.ws.title = "Written by the app".into();
    app.save_db(&path)?;

    agent.ws.title = "Written by the agent".into();
    let refused = agent.save_db(&path);
    assert!(matches!(refused, Err(SmbError::Stale(_))), "{refused:?}");
    assert_eq!(title_on_disk(&path)?, "Written by the app");
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn refresh_loads_the_other_writers_data_and_then_saving_works() -> Result<(), SmbError> {
    let path = temp_db("refresh");
    let mut app = SmbEngine::open_or_seed(&path)?;
    let mut agent = SmbEngine::open_or_seed(&path)?;
    assert!(!agent.refresh_if_changed(&path)?);

    app.ws.title = "Written by the app".into();
    app.save_db(&path)?;

    assert!(agent.refresh_if_changed(&path)?);
    assert_eq!(agent.ws.title, "Written by the app");
    agent.ws.title = "Then the agent".into();
    agent.save_db(&path)?;
    assert_eq!(title_on_disk(&path)?, "Then the agent");
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn an_engine_that_never_loaded_the_database_cannot_overwrite_it() -> Result<(), SmbError> {
    let path = temp_db("demo_over_real");
    let mut real = SmbEngine::open_or_seed(&path)?;
    real.ws.title = "My real company".into();
    real.save_db(&path)?;

    let mut demo = SmbEngine::new_with_demo();
    let refused = demo.save_db(&path);
    assert!(matches!(refused, Err(SmbError::Stale(_))), "{refused:?}");
    assert_eq!(title_on_disk(&path)?, "My real company");
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn an_unreadable_database_is_an_error_and_is_not_touched() -> Result<(), SmbError> {
    let path = temp_db("garbage");
    let garbage = b"this is not a database, it is somebody's damaged file".repeat(40);
    std::fs::write(&path, &garbage).map_err(|e| SmbError::Io(e.to_string()))?;

    assert!(SmbEngine::open_or_seed(&path).is_err());
    let after = std::fs::read(&path).map_err(|e| SmbError::Io(e.to_string()))?;
    assert!(after == garbage, "the unreadable file was changed");
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn a_fresh_engine_saves_repeatedly_to_a_new_file() -> Result<(), SmbError> {
    let path = temp_db("fresh");
    let mut engine = SmbEngine::new_with_demo();
    engine.save_db(&path)?;
    engine.ws.title = "Second save".into();
    engine.save_db(&path)?;
    assert_eq!(title_on_disk(&path)?, "Second save");
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn a_real_company_without_a_backup_is_told_first_and_the_demo_is_not() -> Result<(), SmbError> {
    use crate::attention::AttentionKind;
    let dir = std::env::temp_dir().join(format!("smb_nb_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).map_err(|e| SmbError::Io(e.to_string()))?;
    let path = dir.join("smbcraft.db");
    let mut engine = SmbEngine::open_or_seed(&path)?;
    engine.set_craft_links(Some(crate::CraftLinks::for_smb_db(&path)));
    let kinds = |e: &SmbEngine| e.attention().iter().map(|i| i.kind).collect::<Vec<_>>();
    assert!(!kinds(&engine).contains(&AttentionKind::Backup));

    engine.ws.demo = false;
    assert_eq!(kinds(&engine).first(), Some(&AttentionKind::Backup));
    engine.set_role(crate::auth::Role::Viewer);
    assert!(!kinds(&engine).contains(&AttentionKind::Backup));
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[test]
fn a_client_address_is_kept_and_an_older_database_opens_without_one() -> Result<(), SmbError> {
    let path = temp_db("address");
    let mut engine = SmbEngine::open_or_seed(&path)?;
    let id = engine.ws.clients[0].id.clone();
    engine.execute(crate::Command::SetClientAddress {
        id,
        street: "Musterweg 2".into(),
        postcode: "1040".into(),
        city: "Wien".into(),
        country: "at".into(),
        uid: Some("atu 12345678".into()),
    })?;
    let set = engine.ws.clients[0].address.clone();
    assert_eq!(
        (set.country.as_str(), set.uid.as_str()),
        ("AT", "ATU12345678")
    );
    engine.save_db(&path)?;
    let loaded = db::load_from_db(&path)?.map(|ws| ws.clients[0].address.clone());
    assert_eq!(loaded, Some(set));

    // A database written before clients had an address.
    rusqlite::Connection::open(&path)
        .and_then(|c| c.execute_batch("ALTER TABLE clients DROP COLUMN address_json"))
        .map_err(|e| SmbError::Io(e.to_string()))?;
    let old = db::load_from_db(&path)?.map(|ws| ws.clients[0].address.clone());
    assert_eq!(old, Some(crate::model::ClientAddress::default()));
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[test]
fn a_copy_to_another_file_leaves_the_engine_on_its_own_database() -> Result<(), SmbError> {
    let path = temp_db("main");
    let copy = temp_db("copy");
    let mut engine = SmbEngine::open_or_seed(&path)?;
    engine.save_db(&copy)?;
    engine.ws.title = "After the copy".into();
    engine.save_db(&path)?;
    assert_eq!(title_on_disk(&path)?, "After the copy");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&copy);
    Ok(())
}
