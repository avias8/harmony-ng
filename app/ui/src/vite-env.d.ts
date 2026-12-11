/// <reference types="svelte" />
/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** `'1'` in the Tauri shell's build (`--mode shell`, `.env.shell`); unset in the Hub's build. */
  readonly VITE_HNG_SHELL?: string;
}
