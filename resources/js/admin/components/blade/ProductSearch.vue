<!-- A Blade component whose wrapper only passed its attributes on: `VProductSearch`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VProductSearch from '../internal/products/search/VProductSearch.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VProductSearch ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VProductSearch>
</template>
