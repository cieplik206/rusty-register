<!-- `admin::accordion`: a panel whose content the header's arrow shows and hides. -->
<script setup lang="ts">
import { ref } from 'vue'

import VAccordion from '../internal/accordion/VAccordion.vue'
import { forwardExpose, type SlotAttrs } from './attrs'

defineOptions({ inheritAttrs: false })
withDefaults(defineProps<{ isActive?: boolean | string; slotAttrs?: SlotAttrs }>(), { isActive: true, slotAttrs: undefined })
const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <div v-bind="$attrs" class="box-shadow rounded-sm bg-white dark:bg-gray-900">
        <VAccordion ref="inner" :is-active="isActive === true || isActive === '1' || isActive === 'true' ? '1' : ''">
            <template v-if="$slots.header" #header="{ toggle, isOpen }">
                <div v-bind="slotAttrs?.header" class="flex items-center justify-between p-1.5">
                    <slot name="header" :toggle="toggle" :is-open="isOpen" />
                    <button
                        type="button"
                        class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-950"
                        :class="[isOpen ? 'icon-arrow-up' : 'icon-arrow-down']"
                        :aria-expanded="isOpen ? 'true' : 'false'"
                        @click="toggle"
                    ></button>
                </div>
            </template>
            <template v-if="$slots.content" #content="{ isOpen }">
                <div v-show="isOpen" v-bind="slotAttrs?.content" class="px-4 pb-4 wrap-anywhere"><slot name="content" :is-open="isOpen" /></div>
            </template>
        </VAccordion>
    </div>
</template>
