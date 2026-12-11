import type { Ref } from 'vue'

/** The attributes a Blade component's `only([...])` keeps for vee-validate's `<v-field>`. */
export const FIELD_KEYS = ['name', 'value', 'modelValue', 'onUpdate:modelValue', 'rules', 'label', 'key'] as const

/** Splits a wrapper's attributes into those for `<v-field>` and those for the control. */
export function splitFieldAttrs(attrs: Record<string, unknown>, keep: readonly string[] = FIELD_KEYS) {
    const field: Record<string, unknown> = {}
    const control: Record<string, unknown> = {}
    for (const [key, value] of Object.entries(attrs)) {
        if (keep.includes(key)) {
            field[key] = value
        } else {
            control[key] = value
        }
    }
    return { field, control }
}

/** Without `keys`. */
export function except(attrs: Record<string, unknown>, keys: readonly string[]): Record<string, unknown> {
    return Object.fromEntries(Object.entries(attrs).filter(([key]) => !keys.includes(key)))
}

/**
 * What a wrapper exposes to `ref`: the inner component's methods and state. Screens call
 * `this.$refs.modal.toggle()` or `this.$refs.datagrid.get()` on the wrapper, as they called them
 * on the Blade component's Vue component.
 */
export function forwardExpose<T extends object>(inner: Ref<T | null | undefined>): Record<string, unknown> {
    return new Proxy(
        {},
        {
            get(_target, key) {
                const instance = inner.value as Record<string | symbol, unknown> | null | undefined
                const value = instance?.[key]
                return typeof value === 'function' ? (value as (...args: unknown[]) => unknown).bind(instance) : value
            },
            has(_target, key) {
                return typeof key === 'string' && !key.startsWith('__v')
            },
        },
    )
}

/** The attributes `:slot-attrs` gives one of a component's slots. */
export type SlotAttrs = Record<string, Record<string, unknown>> | undefined
