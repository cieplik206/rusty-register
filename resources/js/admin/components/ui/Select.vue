<!-- `Select`: a native select with the shared look, from `options` or `<option>`s in the slot. -->
<script setup lang="ts">
import { INPUT_ERROR_CLASS, SELECT_CLASS } from './variants'

export type SelectOption = { value: string | number; label: string; disabled?: boolean }

withDefaults(
    defineProps<{ options?: SelectOption[]; placeholder?: string; invalid?: boolean; describedBy?: string }>(),
    { options: () => [], placeholder: undefined, invalid: false, describedBy: undefined },
)

const model = defineModel<string | number | null>({ default: '' })
</script>

<template>
    <select
        v-model="model"
        :class="[SELECT_CLASS, invalid ? INPUT_ERROR_CLASS : '']"
        :aria-invalid="invalid ? 'true' : undefined"
        :aria-describedby="describedBy"
    >
        <option v-if="placeholder !== undefined" value="" disabled>{{ placeholder }}</option>
        <option v-for="option in options" :key="option.value" :value="option.value" :disabled="option.disabled">
            {{ option.label }}
        </option>
        <slot />
    </select>
</template>
