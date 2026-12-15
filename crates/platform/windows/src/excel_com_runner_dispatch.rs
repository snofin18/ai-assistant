//! Response and terminal-command helpers for the Excel COM worker loop.

use super::{
    ExcelComBackend, PlatformResult, ResponseSender, RunnerCommand, RunnerResponse, RunnerState,
};

pub(super) fn execute_runner_command<B>(
    state: &mut RunnerState,
    backend: &mut B,
    command: RunnerCommand,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    match command {
        RunnerCommand::CreateApplication(response) => {
            command_result(response, state.create_application(backend))
        }
        RunnerCommand::ApplicationProcessId(response) => {
            command_result(response, state.application_process_id())
        }
        #[cfg(test)]
        RunnerCommand::QuitApplication(response) => {
            command_result(response, state.quit_application(backend))
        }
        RunnerCommand::OpenReadOnlyWorkbook { path, response } => {
            command_result(response, state.open_read_only(backend, &path))
        }
        RunnerCommand::OpenWritableWorkbook { path, response } => {
            command_result(response, state.open_writable(backend, &path))
        }
        RunnerCommand::ReadActiveSheetText {
            runner_id,
            session_id,
            address,
            response,
        } => command_result(
            response,
            state.read_active_sheet_text(backend, runner_id, session_id, &address),
        ),
        RunnerCommand::ReadWorkbook {
            runner_id,
            session_id,
            response,
        } => command_result(
            response,
            state.read_workbook(backend, runner_id, session_id),
        ),
        RunnerCommand::ReadRange {
            runner_id,
            session_id,
            selector,
            mode,
            response,
        } => command_result(
            response,
            state.read_range(backend, runner_id, session_id, &selector, mode),
        ),
        RunnerCommand::ResolveSaveHelperRange(command) => {
            super::save_helper::execute_resolve_save_helper_range_command(state, backend, command)
        }
        RunnerCommand::VerifyOwnership {
            runner_id,
            session_id,
            response,
        } => command_result(
            response,
            state.verify_ownership(backend, runner_id, session_id),
        ),
        #[cfg(test)]
        RunnerCommand::WriteAcceptance { request, response } => {
            write_acceptance_command(state, backend, response, &request)
        }
        RunnerCommand::CloseWorkbook {
            runner_id,
            session_id,
            response,
        } => command_result(
            response,
            state.close_workbook(backend, runner_id, session_id),
        ),
        RunnerCommand::Shutdown(response) => shutdown_command(state, backend, response),
    }
}

const fn command_result(
    response: ResponseSender,
    result: RunnerResponse,
) -> (ResponseSender, RunnerResponse, bool) {
    (response, result, false)
}

pub(super) fn send_response(sender: &ResponseSender, response: RunnerResponse) -> Result<(), ()> {
    sender.send(response).map_err(|_| ())
}

pub(super) fn shutdown_result(result: RunnerResponse) -> PlatformResult<()> {
    result.map(|_| ())
}

pub(super) fn shutdown_command<B>(
    state: &mut RunnerState,
    backend: &mut B,
    response: ResponseSender,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    (response, state.shutdown(backend), true)
}

#[cfg(test)]
pub(super) fn write_acceptance_command<B>(
    state: &mut RunnerState,
    backend: &mut B,
    response: ResponseSender,
    request: &super::ExcelWriteAcceptanceRequest,
) -> (ResponseSender, RunnerResponse, bool)
where
    B: ExcelComBackend,
{
    (
        response,
        state.execute_write_acceptance(backend, request),
        false,
    )
}
