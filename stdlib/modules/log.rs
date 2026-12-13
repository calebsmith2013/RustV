async fn write(level: &str, message: String) {
    let task = tokio::task::try_id().map_or_else(|| "main".into(), |id| id.to_string());
    rustv_std::rv_stderr(format!("{level} [task={task}] {message}")).await;
}
pub async fn rv_info(message: String) {
    write("INFO", message).await;
}
pub async fn rv_error(message: String) {
    write("ERROR", message).await;
}
pub async fn rv_warn(message: String) {
    write("WARN", message).await;
}
pub async fn rv_debug(message: String) {
    write("DEBUG", message).await;
}
