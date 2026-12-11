<!--
    `Button`: the panel's button. Its look is the variant's (`variants.ts`); while `loading` it shows
    a spinner, is marked busy, and ignores further clicks, so a form cannot be sent twice.
-->
<script setup lang="ts">
import { computed } from 'vue'

import { BUTTON_CLASS, type ButtonVariant } from './variants'

const props = withDefaults(
    defineProps<{
        variant?: ButtonVariant
        type?: 'button' | 'submit' | 'reset'
        loading?: boolean
        disabled?: boolean
    }>(),
    { variant: 'primary', type: 'button', loading: false, disabled: false },
)

const emit = defineEmits<{ click: [event: MouseEvent] }>()

const blocked = computed(() => props.loading || props.disabled)

function onClick(event: MouseEvent): void {
    if (blocked.value) {
        event.preventDefault()
        event.stopPropagation()
        return
    }
    emit('click', event)
}
</script>

<template>
    <button
        :type="type"
        :class="[BUTTON_CLASS[variant], 'inline-flex items-center justify-center gap-2']"
        :disabled="disabled"
        :aria-busy="loading ? 'true' : undefined"
        :aria-disabled="blocked ? 'true' : undefined"
        @click="onClick"
    >
        <svg v-if="loading" class="h-4 w-4 animate-spin" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
            <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"></path>
        </svg>
        <slot />
    </button>
</template>
