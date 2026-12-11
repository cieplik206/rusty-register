<!--
    `Dialog`: a modal dialog, teleported to `<body>` (where the theme's `data-theme` still applies,
    since it sits on `<html>`). While open it keeps the keyboard focus inside, Escape and the
    overlay close it, and closing hands the focus back to whatever opened it.
-->
<script setup lang="ts">
import { useId } from 'vue'

import { DIALOG_CLASS } from './variants'

withDefaults(defineProps<{ title: string; closeLabel?: string; dismissible?: boolean }>(), {
    closeLabel: 'Close',
    dismissible: true,
})

const open = defineModel<boolean>('open', { default: false })
const titleId = useId()

function close(): void {
    open.value = false
}
</script>

<template>
    <Teleport to="body">
        <div v-if="open" :class="DIALOG_CLASS.overlay" @click="dismissible && close()"></div>
        <div v-if="open" class="fixed inset-0 z-80 flex items-end justify-center overflow-y-auto p-4 sm:items-center" @click.self="dismissible && close()">
            <div
                v-focus-trap="dismissible ? close : undefined"
                role="dialog"
                aria-modal="true"
                :aria-labelledby="titleId"
                :class="DIALOG_CLASS.panel"
            >
                <div :class="DIALOG_CLASS.header">
                    <h2 :id="titleId">{{ title }}</h2>
                    <button
                        v-if="dismissible"
                        type="button"
                        data-dismiss
                        class="icon-cross cursor-pointer rounded-md text-3xl hover:bg-gray-100 dark:hover:bg-gray-950"
                        :aria-label="closeLabel"
                        @click="close"
                    ></button>
                </div>
                <div :class="DIALOG_CLASS.body"><slot :close="close" /></div>
                <div v-if="$slots.footer" :class="DIALOG_CLASS.footer"><slot name="footer" :close="close" /></div>
            </div>
        </div>
    </Teleport>
</template>
