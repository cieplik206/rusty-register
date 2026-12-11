/**
 * The registry of section components: the Vue components add-ons render on the panel's screens.
 *
 * A Rust plugin answers a mount point with `Section::component("acme.payment-notes", props)`; the
 * shop's extensions bundle (`resources/js/admin-extensions.ts`, built by the shop) imports the
 * add-on's component and registers it under that same key with `registerSectionComponent`. Only
 * components registered here are ever rendered: the server names a key, never code.
 *
 * Keys are the add-on's own, dotted and namespaced (`acme.payment-notes`). Registering a key a
 * second time is refused: the first registration stays, and the refusal is reported on the
 * console and in `registrationErrors()`, so two add-ons cannot silently replace each other.
 */
import { markRaw, type Component } from 'vue'

const components = new Map<string, Component>()
const errors: string[] = []

const KEY = /^[a-z0-9][a-z0-9_-]*(\.[a-z0-9][a-z0-9_-]*)+$/

export function registerSectionComponent(key: string, component: Component): boolean {
    if (!KEY.test(key)) {
        const message = `[rusty-register] Section component key "${key}" is not a dotted, namespaced key such as "acme.payment-notes".`
        errors.push(message)
        console.error(message)
        return false
    }
    const existing = components.get(key)
    if (existing && existing !== component) {
        const message = `[rusty-register] Section component "${key}" is already registered; the second registration was ignored.`
        errors.push(message)
        console.error(message)
        return false
    }
    components.set(key, markRaw(component))
    return true
}

/** Register several components at once: `{ 'acme.payment-notes': PaymentNotes }`. */
export function registerSectionComponents(map: Record<string, Component>): void {
    for (const [key, component] of Object.entries(map)) {
        registerSectionComponent(key, component)
    }
}

export function sectionComponent(key: string): Component | undefined {
    return components.get(key)
}

export function registeredSectionComponents(): string[] {
    return [...components.keys()].sort()
}

export function registrationErrors(): readonly string[] {
    return errors
}
