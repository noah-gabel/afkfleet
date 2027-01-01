// The UI package's public entry: the desktop app (and later the web build) render `App`
// with its platform's `ApiClient`. The API's types come from `@afkfleet/ui/generated/<Type>`,
// one import per type.

export { App } from "./App";
export {
  API_METHODS,
  type ApiClient,
  ApiError,
  type ApiMethod,
  isCommandError,
  toApiError,
} from "./api";
