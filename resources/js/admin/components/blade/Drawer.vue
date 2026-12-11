<!-- `admin::drawer`: a panel sliding in from an edge. `ref` exposes `open()`, `close()`, `toggle()`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VDrawer from '../internal/drawer/VDrawer.vue'
import { forwardExpose, type SlotAttrs } from './attrs'

withDefaults(
    defineProps<{ isActive?: boolean | string; position?: string; width?: string; slotAttrs?: SlotAttrs }>(),
    { isActive: false, position: 'right', width: '500px', slotAttrs: undefined },
)
const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VDrawer
        ref="inner"
        :is-active="isActive === true || isActive === '1' || isActive === 'true' ? '1' : ''"
        :position="position"
        :width="width"
    >
        <template v-if="$slots.toggle" #toggle><slot name="toggle" /></template>
        <template v-if="$slots.header" #header="{ close }">
            <div v-bind="slotAttrs?.header" class="grid gap-y-2.5 border-b p-3 dark:border-gray-800 max-sm:px-4">
                <slot name="header" :close="close" />
                <div class="absolute top-3 ltr:right-3 rtl:left-3">
                    <button
                        type="button"
                        class="icon-cross cursor-pointer rounded-md text-3xl hover:bg-gray-100 dark:hover:bg-gray-950"
                        aria-label="Close"
                        @click="close"
                    ></button>
                </div>
            </div>
        </template>
        <template v-if="$slots.content" #content>
            <div v-bind="slotAttrs?.content" class="flex-1 overflow-auto p-3 max-sm:px-4"><slot name="content" /></div>
        </template>
        <template v-if="$slots.footer" #footer>
            <div v-bind="slotAttrs?.footer" class="pb-8"><slot name="footer" /></div>
        </template>
    </VDrawer>
</template>
