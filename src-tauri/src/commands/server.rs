//! Commands de Tauri para el ciclo de vida de los servidores.
//!
//! Capa delgada: toda la lógica vive en `crate::runtime`. Aquí solo se
//! adapta la firma que espera el frontend (`invoke("start_instance", {id})`).

use tauri::State;

use crate::runtime::{InstanceRuntime, ResourceUsage};

/// RAM y CPU del server ahora (el medidor discreto). `None` si no corre.
#[tauri::command]
pub async fn get_instance_usage(runtime: State<'_, InstanceRuntime>, id: String) -> Result<Option<ResourceUsage>, String> {
    Ok(runtime.usage(&id))
}

#[tauri::command]
pub async fn start_instance(runtime: State<'_, InstanceRuntime>, id: String) -> Result<(), String> {
    Ok(runtime.start(&id)?)
}

#[tauri::command]
pub async fn stop_instance(runtime: State<'_, InstanceRuntime>, id: String) -> Result<(), String> {
    Ok(runtime.stop(&id)?)
}

#[tauri::command]
pub async fn kill_instance(runtime: State<'_, InstanceRuntime>, id: String) -> Result<(), String> {
    runtime.kill(&id);
    Ok(())
}

#[tauri::command]
pub async fn send_command(
    runtime: State<'_, InstanceRuntime>,
    id: String,
    command: String,
) -> Result<(), String> {
    Ok(runtime.send_command(&id, &command)?)
}
