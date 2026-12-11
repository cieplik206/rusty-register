<!--
    `admin::form`: a vee-validate form.

    With `as`, it is the ajax or slot form the screen drives itself (`<AdminForm v-slot="{ ... }"
    as="div">`). Otherwise it is a traditional form posting to `action`, with the CSRF token, the
    method override, and the validation errors the server answered seeded under both their dotted
    and bracketed names.
-->
<script setup lang="ts">
import { computed, getCurrentInstance, provide, ref, shallowReactive, useAttrs } from 'vue'

import { forwardExpose } from './attrs'
import { $csrf, $emitter, $errors } from '../../runtime'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{ method?: string }>(), { method: 'POST' })
const attrs = useAttrs()
const instance = getCurrentInstance()
const inner = ref()
defineExpose(forwardExpose(inner))

const ajax = computed(() => 'as' in attrs)

/**
 * The form's slot scope (`errors`, `setFieldError`...), for controls that read it without being
 * handed it, as the Blade media components did.
 */
const scope = shallowReactive<Record<string, unknown>>({})
provide('adminFormSlot', scope)
function capture<T extends Record<string, unknown>>(slotProps: T): T {
    scope.errors = slotProps.errors
    scope.setFieldError = slotProps.setFieldError
    return slotProps
}
const method = computed(() => props.method.toUpperCase())

/** Laravel keys a nested field's errors with dots; the input carries the same path in brackets. */
const initialErrors = computed(() => {
    const errors: Record<string, string> = {}
    for (const [key, value] of Object.entries($errors())) {
        const message = Array.isArray(value) ? String(value[0]) : String(value)
        errors[key] = message
        if (key.includes('.')) {
            const [first, ...rest] = key.split('.')
            errors[first + rest.map((part) => `[${part}]`).join('')] = message
        }
    }
    return errors
})

/** Scrolls to and focuses the first invalid field, as the panel's root did before the port. */
function onInvalidSubmit({ errors }: { errors: Record<string, string | string[]> }): void {
    setTimeout(() => {
        const keys = Object.entries(errors).filter(([, value]) => value && value.length)
        if (!keys.length) {
            return
        }
        const key = keys[0][0]
        const root = (instance?.proxy?.$el as HTMLElement | undefined)?.ownerDocument ?? document
        const element =
            root.querySelector<HTMLElement>(`[name="${key}"]`) ??
            root.querySelector<HTMLElement>(`[name="${key}[]"]`) ??
            root.querySelector<HTMLElement>(`[name^="${key}"]`)
        if (element) {
            element.scrollIntoView({ behavior: 'smooth', block: 'center' })
            element.focus?.()
        } else {
            $emitter.emit('add-flash', {
                type: 'error',
                message: keys.map(([, value]) => (Array.isArray(value) ? value.join(', ') : value)).join(' '),
            })
        }
    }, 100)
}
</script>

<template>
    <v-form ref="inner" v-if="ajax" v-slot="slotProps" v-bind="attrs">
        <slot v-bind="capture(slotProps)" />
    </v-form>

    <v-form
        v-else
        ref="inner"
        v-slot="slotProps"
        :method="method === 'GET' ? 'GET' : 'POST'"
        :initial-errors="initialErrors"
        v-bind="attrs"
        @invalid-submit="onInvalidSubmit"
    >
        <input v-if="!['HEAD', 'GET', 'OPTIONS'].includes(method)" type="hidden" name="_token" :value="$csrf()" />
        <input v-if="!['GET', 'POST'].includes(method)" type="hidden" name="_method" :value="method" />
        <slot v-bind="capture(slotProps)" />
    </v-form>
</template>
