// What a platform implements (ADR-0017): the client's contract and its errors. It brings no screen,
// so the page of either interface can take it alone (ADR-0083).
export type { ApiClient, ApiMethod } from "./ApiClient";
export { API_METHODS } from "./ApiClient";
export { ApiError, isCommandError, toApiError } from "./ApiError";
