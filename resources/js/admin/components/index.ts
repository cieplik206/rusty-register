/**
 * The components every admin screen can use without importing them.
 *
 * - The Blade components' replacements (`components/blade/*.vue`), under the names the converted
 *   screens use (`FormControl`, `Dialog`, `DataTable`...).
 * - The panel's own `V*` components (`components/internal/**`), under their kebab tags
 *   (`v-tree-checkbox`), for screens and render functions that look them up by tag.
 * - The page scaffolds (`ListPage`, `DetailPage`, `FormPage`, `PageHeader`) and `SectionOutlet`.
 * - `Shimmer`, the loading placeholders, and `vue-cal`, the bookings calendar.
 */
import { h, resolveComponent, type App, type Component } from 'vue'
import VueCal from 'vue-cal'
import 'vue-cal/dist/vuecal.css'

import SectionOutlet from '../sections/SectionOutlet.vue'
import Shimmer from './Shimmer.vue'

const blade = import.meta.glob<Component>('./blade/*.vue', { eager: true, import: 'default' })
const pages = import.meta.glob<Component>('./page/*.vue', { eager: true, import: 'default' })
const internal = import.meta.glob<Component>('./internal/**/V*.vue', { eager: true, import: 'default' })

/** `VTreeCheckbox` → `v-tree-checkbox`. */
export function kebabTag(file: string): string {
    const name = file.split('/').pop()!.replace(/\.vue$/, '')
    return 'v' + name.slice(1).replace(/([A-Z])/g, (m) => '-' + m.toLowerCase())
}

export function registerComponents(app: App): void {
    for (const [file, component] of Object.entries(blade)) {
        app.component(file.split('/').pop()!.replace(/\.vue$/, ''), component)
    }
    for (const [file, component] of Object.entries(internal)) {
        app.component(kebabTag(file), component)
    }
    for (const [file, component] of Object.entries(pages)) {
        app.component(file.split('/').pop()!.replace(/\.vue$/, ''), component)
    }
    app.component('Shimmer', Shimmer)
    app.component('SectionOutlet', SectionOutlet)
    app.component('vue-cal', VueCal as Component)

    // Render functions written for the Blade-era runtime reach these through `this`.
    app.config.globalProperties.$h = h
    app.config.globalProperties.$resolveComponent = resolveComponent
}

declare module 'vue' {
    interface ComponentCustomProperties {
        $h: typeof h
        $resolveComponent: typeof resolveComponent
    }
}
