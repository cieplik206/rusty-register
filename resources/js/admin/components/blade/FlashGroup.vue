<!--
    `admin::flash-group`: the toasts of flash messages. A response's `flash` props are shown when the
    page arrives; anything on the page can add one with `$emitter.emit('add-flash', {type, message})`.
-->
<script setup lang="ts">
import { usePage } from '@inertiajs/vue3'
import { nextTick, onMounted, watch } from 'vue'

import { $emitter } from '@admin/runtime'
import VFlashGroup from '../internal/flash-group/VFlashGroup.vue'

const page = usePage()

function show(flash: Record<string, unknown> | undefined): void {
    for (const type of ['success', 'warning', 'error', 'info']) {
        const message = flash?.[type]
        if (typeof message === 'string' && message !== '') {
            $emitter.emit('add-flash', { type, message })
        }
    }
}

onMounted(() => nextTick(() => show(page.props.flash as Record<string, unknown>)))
watch(
    () => page.props.flash,
    (flash) => show(flash as Record<string, unknown>),
)
</script>

<template>
    <VFlashGroup />
</template>
