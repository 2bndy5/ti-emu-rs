use std::io::Write as _;

pub struct SimpleLogger;
impl log::Log for SimpleLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        let mut stdout = std::io::stdout().lock();
        if record.target() == "CI_LOG_GROUPING" {
            // this log is meant to manipulate a CI workflow's log grouping
            writeln!(stdout, "{}", record.args()).expect("Failed to write log command to stdout");
            stdout
                .flush()
                .expect("Failed to flush log command in stdout");
        } else if self.enabled(record.metadata()) {
            let module = record.module_path();
            if module.is_none_or(|v| v.starts_with("egui_app")) {
                writeln!(stdout, "[{}]: {}", record.level(), record.args())
                    .expect("Failed to write log message to stdout");
            } else if let Some(module) = module {
                writeln!(
                    stdout,
                    "[{}]{{{}:{}}}: {}",
                    record.level(),
                    module,
                    record.line().unwrap_or_default(),
                    record.args()
                )
                .expect("Failed to write detailed log message to stdout");
            }
            stdout
                .flush()
                .expect("Failed to flush log message in stdout");
        }
    }

    fn flush(&self) {}
}
