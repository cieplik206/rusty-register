<!-- `TextInput`: a text, e-mail, number or password input with the shared look and error state. -->
<script setup lang="ts">
import { INPUT_CLASS, INPUT_ERROR_CLASS } from './variants'

withDefaults(
    defineProps<{
        type?: 'text' | 'email' | 'number' | 'password' | 'search' | 'url' | 'tel'
        invalid?: boolean
        describedBy?: string
    }>(),
    { type: 'text', invalid: false, describedBy: undefined },
)

const model = defineModel<string | number | null>({ default: '' })
</script>

<template>
    <input
        v-model="model"
        :type="type"
        :class="[INPUT_CLASS, invalid ? INPUT_ERROR_CLASS : '']"
        :aria-invalid="invalid ? 'true' : undefined"
        :aria-describedby="describedBy"
    />
</template>
