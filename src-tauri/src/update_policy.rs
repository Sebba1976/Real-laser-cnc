//! UI-independent authorization rule shared by the desktop update adapter.
pub fn authorize_install(confirmed: bool, machine_active: bool) -> Result<(), &'static str> {
    if !confirmed {
        return Err("Confirm download, installation and restart first");
    }
    if machine_active {
        return Err("Stop the job and disconnect the machine before installing an update");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_requires_consent_and_disconnected_machine() {
        for confirmed in [false, true] {
            for active in [false, true] {
                assert_eq!(
                    authorize_install(confirmed, active).is_ok(),
                    confirmed && !active
                );
            }
        }
    }
}
