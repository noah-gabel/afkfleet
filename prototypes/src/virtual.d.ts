// What vite.config.ts makes at build time.
declare module "virtual:textures" {
  /** Mojang's textures by name, as base64, in the user's own file; null in every other build. */
  const textures: Readonly<Record<string, string>> | null;
  export default textures;
}
