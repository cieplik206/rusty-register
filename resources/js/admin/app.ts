/**
 * The admin panel's entry: an Inertia app whose pages are the Vue screens under
 * `resources/js/pages/Admin`. Pages render inside `AdminLayout` unless they name another layout
 * (the sign-in pages use `GuestLayout`).
 *
 * Before the first page mounts, the runtime loads its translations and routes (see
 * `runtime.ts`), and the shop's extensions bundle, which the root view loads before this entry,
 * has registered its section components (see `sdk/index.ts`).
 */
import '../../css/admin/app.css'

import { createInertiaApp } from '@inertiajs/vue3'
import type { DefineComponent } from 'vue'
import { createApp, h } from 'vue'

import { registerComponents } from './components'
import './plugins/chart'
import Draggable from './plugins/draggable'
import Flatpickr from './plugins/flatpickr.js'
import VeeValidate from './plugins/vee-validate.js'
import AdminLayout from './layouts/AdminLayout.vue'
import { loadBootstrap, RuntimePlugin } from './runtime'
import { installDirectives } from './directives'

const pages = import.meta.glob<{ default: DefineComponent }>('../pages/**/*.vue')

export function resolvePage(name: string): Promise<DefineComponent> {
    const page = pages[`../pages/${name}.vue`]
    if (!page) {
        throw new Error(`The admin panel has no page ${name}.`)
    }
    return page().then((module) => module.default)
}

void createInertiaApp({
    resolve: resolvePage,
    layout: () => AdminLayout,
    title: (title) => title,
    progress: { color: 'var(--rr-action)', delay: 150 },
    async setup({ el, App, props, plugin }) {
        const shared = (props.initialPage.props as { panel?: { ui?: { bootstrap_url?: string } } }).panel
        if (shared?.ui?.bootstrap_url) {
            await loadBootstrap(shared.ui.bootstrap_url)
        }

        if (document.querySelector('meta[name="broadcasting"]')) {
            await import('./plugins/echo.js')
        }

        const app = createApp({ render: () => h(App, props) })
        app.use(plugin).use(RuntimePlugin).use(VeeValidate).use(Flatpickr).use(Draggable)
        registerComponents(app)
        installDirectives(app)
        app.mount(el as HTMLElement)
    },
})
