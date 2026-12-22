/**
 * Whether this build offers to import a Football Manager save. A build made with
 * `APFM_WORLD_IMPORT=off` (see `vite.config.ts`) carries the generated world only.
 */
export const WORLD_IMPORT_OFFERED: boolean = __APP_WORLD_IMPORT__;
