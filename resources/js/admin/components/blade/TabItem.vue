<!-- A Blade component whose wrapper only passed its attributes on: `VTabItem`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VTabItem from '../internal/tabs/item/VTabItem.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VTabItem ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VTabItem>
</template>
