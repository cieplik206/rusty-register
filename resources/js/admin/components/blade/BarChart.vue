<!-- A Blade component whose wrapper only passed its attributes on: `VChartsBar`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VChartsBar from '../internal/charts/bar/VChartsBar.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VChartsBar ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VChartsBar>
</template>
