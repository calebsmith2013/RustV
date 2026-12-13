pub trait RvExitStatus {
    fn exit_status(self) -> std::process::ExitCode;
}
impl RvExitStatus for () {
    fn exit_status(self) -> std::process::ExitCode {
        std::process::ExitCode::SUCCESS
    }
}
impl RvExitStatus for u64 {
    fn exit_status(self) -> std::process::ExitCode {
        std::process::ExitCode::from(u8::try_from(self).unwrap_or(1))
    }
}
impl<T: RvExitStatus> RvExitStatus for std::result::Result<T, String> {
    fn exit_status(self) -> std::process::ExitCode {
        match self {
            Ok(status) => status.exit_status(),
            Err(message) => {
                eprintln!("Error: {message}");
                std::process::ExitCode::FAILURE
            }
        }
    }
}
