/**
 * Builds the shop's admin extensions (`resources/js/admin-extensions.ts`) into
 * `public/themes/admin/extensions`: `npm run build:admin-extensions`.
 *
 * Published by `rusty-register:publish` and replaced by `rusty-register:publish --assets`; keep
 * the shop's changes in the entry, not here.
 *
 * `vue`, `@inertiajs/vue3` and `@rusty-register/admin` stay bare imports: the panel's import map
 * points them at the panel's own chunks, so add-on components run on the panel's Vue instance
 * and share its registry, controls and theme. After the build the panel serves only these
 * files: no Node, no Vite server, no CDN.
 */
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

export default defineConfig({
    base: './',
    publicDir: false,
    plugins: [vue(), tailwindcss()],
    build: {
        outDir: 'public/themes/admin/extensions',
        emptyOutDir: true,
        manifest: 'manifest.json',
        sourcemap: false,
        rollupOptions: {
            preserveEntrySignatures: 'strict',
            input: ['resources/js/admin-extensions.ts'],
            external: ['vue', '@inertiajs/vue3', '@rusty-register/admin'],
        },
    },
})
