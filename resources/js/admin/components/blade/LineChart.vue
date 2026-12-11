<!-- A Blade component whose wrapper only passed its attributes on: `VChartsLine`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VChartsLine from '../internal/charts/line/VChartsLine.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VChartsLine ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VChartsLine>
</template>
