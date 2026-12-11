<!-- `admin::dropdown`: a toggle and a menu or content panel. -->
<script setup lang="ts">
import { ref } from 'vue'

import VDropdown from '../internal/dropdown/VDropdown.vue'
import { forwardExpose, type SlotAttrs } from './attrs'

withDefaults(defineProps<{ position?: string; fitToggle?: boolean; slotAttrs?: SlotAttrs }>(), {
    position: 'bottom-left',
    fitToggle: false,
    slotAttrs: undefined,
})
const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VDropdown ref="inner" :position="position" :fit-toggle="fitToggle" class="relative">
        <template v-if="$slots.toggle" #toggle><slot name="toggle" /></template>
        <template v-if="$slots.content" #content>
            <div v-bind="slotAttrs?.content" class="p-5"><slot name="content" /></div>
        </template>
        <template v-if="$slots.menu" #menu>
            <ul v-bind="slotAttrs?.menu" class="py-4"><slot name="menu" /></ul>
        </template>
    </VDropdown>
</template>
