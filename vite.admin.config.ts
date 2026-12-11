/**
 * The admin panel's production build: `npm run build:admin`.
 *
 * Writes hashed files and `manifest.json` to `public/themes/admin/panel`, which
 * `rusty-register:publish` copies into an application. The root view reads that manifest, so a
 * built panel needs no Node process, Vite server or CDN.
 *
 * Besides the app entry, the build has one entry per module it shares with a shop's extensions
 * bundle (`shared/vue.ts`, `shared/inertia.ts`, `sdk/index.ts`). The root view's import map points
 * the bare specifiers `vue`, `@inertiajs/vue3` and `@rusty-register/admin` at those chunks, so
 * extensions run on the panel's own Vue instance.
 */
import { cpSync, existsSync, mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath, URL } from 'node:url'

import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig, type Plugin } from 'vite'

/** The TinyMCE plugins the editor component enables. */
const TINYMCE_PLUGINS = ['image', 'media', 'wordcount', 'save', 'fullscreen', 'code', 'table', 'lists', 'link']

/**
 * Copies the minified TinyMCE files the editor loads (core, theme, model, icons, skins and the
 * enabled plugins) to the build's `tinymce/`, from where `plugins/tinymce.ts` loads them.
 */
function tinymce(): Plugin {
    const files = [
        'tinymce.min.js',
        'license.txt',
        'icons/default/icons.min.js',
        'models/dom/model.min.js',
        'themes/silver/theme.min.js',
        ...TINYMCE_PLUGINS.map((name) => `plugins/${name}/plugin.min.js`),
    ]
    return {
        name: 'rusty-register:tinymce',
        apply: 'build',
        writeBundle(options) {
            const from = fileURLToPath(new URL('./node_modules/tinymce', import.meta.url))
            const to = join(options.dir ?? 'public/themes/admin/panel', 'tinymce')
            for (const file of files) {
                mkdirSync(dirname(join(to, file)), { recursive: true })
                cpSync(join(from, file), join(to, file))
            }
            for (const dir of ['skins/ui/oxide', 'skins/ui/oxide-dark', 'skins/content/default', 'skins/content/dark']) {
                if (existsSync(join(from, dir))) {
                    cpSync(join(from, dir), join(to, dir), {
                        recursive: true,
                        filter: (path) => !/\.(js|css)$/.test(path) || /\.min\.(js|css)$/.test(path),
                    })
                }
            }
        },
    }
}

export default defineConfig({
    // Relative, so the panel also works from an application served below the domain's root.
    base: './',
    // Copied as they are to the build's root: the default favicon.
    publicDir: 'resources/js/admin/public',
    resolve: {
        alias: {
            '@admin': fileURLToPath(new URL('./resources/js/admin', import.meta.url)),
            '@pages': fileURLToPath(new URL('./resources/js/pages', import.meta.url)),
            '@admin-assets': fileURLToPath(new URL('./resources/themes/admin/assets', import.meta.url)),
        },
    },
    plugins: [
        vue({
            template: {
                compilerOptions: {
                    // `vue-cal`, the calendar the bookings screen embeds, is a component.
                    isCustomElement: () => false,
                },
            },
        }),
        tailwindcss(),
        tinymce(),
    ],
    build: {
        outDir: 'public/themes/admin/panel',
        emptyOutDir: true,
        manifest: 'manifest.json',
        sourcemap: false,
        chunkSizeWarningLimit: 2048,
        // Every image a file the manifest names: the server resolves them too (`bagisto_asset`).
        assetsInlineLimit: 0,
        rollupOptions: {
            preserveEntrySignatures: 'strict',
            input: {
                app: 'resources/js/admin/app.ts',
                vue: 'resources/js/admin/shared/vue.ts',
                inertia: 'resources/js/admin/shared/inertia.ts',
                sdk: 'resources/js/admin/sdk/index.ts',
            },
        },
    },
})
