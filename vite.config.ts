import babel from '@rolldown/plugin-babel';
import tailwindcss from '@tailwindcss/vite';
import react, { reactCompilerPreset } from '@vitejs/plugin-react';
import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vite';

// Tauri serves the dev build on a fixed port and loads `dist/` in release.
export default defineConfig({
    plugins: [
        react(),
        babel({ presets: [reactCompilerPreset()] }),
        tailwindcss(),
    ],
    resolve: {
        alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
    },
    clearScreen: false,
    server: {
        port: 1420,
        strictPort: true,
        watch: { ignored: ['**/src-tauri/**'] },
    },
    build: {
        target: 'es2022',
        // Loaded from disk by the desktop app, so one bundle is fine.
        chunkSizeWarningLimit: 2000,
    },
});
