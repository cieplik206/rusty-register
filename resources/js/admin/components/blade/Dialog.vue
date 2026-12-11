<!--
    `admin::modal`: a dialog with a header (and its close button), content and footer.
    `ref="name"` exposes `toggle()`, `open()` and `close()`.
-->
<script setup lang="ts">
import { ref } from 'vue'

import VModal from '../internal/modal/VModal.vue'
import { forwardExpose, type SlotAttrs } from './attrs'

withDefaults(defineProps<{ isActive?: boolean | string; slotAttrs?: SlotAttrs }>(), { isActive: false, slotAttrs: undefined })
const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VModal ref="inner" :is-active="isActive === true || isActive === '1' || isActive === 'true' ? '1' : ''">
        <template v-if="$slots.toggle" #toggle><slot name="toggle" /></template>
        <template v-if="$slots.header" #header="{ toggle, isOpen }">
            <div
                v-bind="slotAttrs?.header"
                class="flex items-center justify-between gap-2.5 border-b px-4 py-3 dark:border-gray-800"
            >
                <slot name="header" :toggle="toggle" :is-open="isOpen" />
                <button
                    type="button"
                    class="icon-close cursor-pointer rounded-md text-3xl hover:bg-gray-100 dark:hover:bg-gray-950"
                    :aria-label="$t('admin::app.components.modal.close') === 'admin::app.components.modal.close' ? 'Close' : $t('admin::app.components.modal.close')"
                    @click="toggle"
                ></button>
            </div>
        </template>
        <template v-if="$slots.content" #content>
            <div v-bind="slotAttrs?.content" class="border-b px-4 py-2.5 dark:border-gray-800"><slot name="content" /></div>
        </template>
        <template v-if="$slots.footer" #footer>
            <div v-bind="slotAttrs?.footer" class="flex justify-end px-4 py-2.5"><slot name="footer" /></div>
        </template>
    </VModal>
</template>
