<!--
    `FormField`: a label, the control in the default slot, a hint and the field's error. The slot
    receives `id`, `invalid` and `describedBy` to put on the control, so the label, the error and
    assistive technology all point at it.
-->
<script setup lang="ts">
import { computed, useId } from 'vue'

import { ERROR_CLASS, LABEL_CLASS } from './variants'

const props = defineProps<{
    label?: string
    name?: string
    error?: string | string[] | null
    hint?: string
    required?: boolean
    id?: string
}>()

const generated = useId()
const fieldId = computed(() => props.id ?? `field-${props.name ?? generated}`)
const message = computed(() => (Array.isArray(props.error) ? props.error[0] : props.error) ?? '')
const describedBy = computed(
    () => [message.value ? `${fieldId.value}-error` : '', props.hint ? `${fieldId.value}-hint` : ''].filter(Boolean).join(' ') || undefined,
)
</script>

<template>
    <div class="mb-4">
        <label v-if="label" :for="fieldId" :class="[LABEL_CLASS, required ? 'required' : '']">{{ label }}</label>

        <slot :id="fieldId" :invalid="!!message" :described-by="describedBy" />

        <p v-if="hint" :id="`${fieldId}-hint`" class="mt-1 text-xs text-gray-500 dark:text-gray-400">{{ hint }}</p>

        <p v-if="message" :id="`${fieldId}-error`" :class="ERROR_CLASS" role="alert">{{ message }}</p>
    </div>
</template>
