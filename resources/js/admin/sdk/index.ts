/**
 * `@rusty-register/admin`: what add-ons and the shop's extensions bundle import from the panel.
 *
 * At runtime this module is the core build's `sdk` entry; the root view's import map points the
 * bare specifier at it, so an extensions bundle built by the shop shares the panel's single copy
 * of Vue, Inertia and this registry. Build an extensions bundle with these three left external
 * (see `vite.admin-extensions.config.ts`).
 *
 * - Sections: `registerSectionComponent`, `registerSectionComponents`, `SectionProps`.
 * - Shared controls, themed by `resources/css/admin/theme.css`: `Button`, `FormField`, `TextInput`,
 *   `Select`, `Dialog`, `Badge`, `DataTable`, and the class names they use (`variants`).
 * - The panel's context: `useAdmin()` (translations, routes, CSRF token, permissions) and `http`
 *   (axios sending the CSRF token).
 */
export {
    registerSectionComponent,
    registerSectionComponents,
    registeredSectionComponents,
    registrationErrors,
    sectionComponent,
} from '../sections/registry'
export type { FieldValue, Panel, PanelAction, PanelField, PanelLink, ResolvedSection, SectionProps, Tone } from '../sections/types'
export { default as SectionOutlet } from '../sections/SectionOutlet.vue'

export { default as Badge } from '../components/ui/Badge.vue'
export { default as Button } from '../components/ui/Button.vue'
export { default as DataTable } from '../components/ui/DataTable.vue'
export { default as Dialog } from '../components/ui/Dialog.vue'
export { default as FormField } from '../components/ui/FormField.vue'
export { default as Select } from '../components/ui/Select.vue'
export { default as TextInput } from '../components/ui/TextInput.vue'
export * as variants from '../components/ui/variants'
export type { ButtonVariant } from '../components/ui/variants'

export { useAdmin, http } from './context'
