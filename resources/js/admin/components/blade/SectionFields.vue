<!-- A Blade component whose wrapper only passed its attributes on: `VSectionFields`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VSectionFields from '../internal/appearance/sections/fields/VSectionFields.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VSectionFields ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VSectionFields>
</template>
