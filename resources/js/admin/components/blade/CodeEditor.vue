<!-- A Blade component whose wrapper only passed its attributes on: `VCodeEditor`. -->
<script setup lang="ts">
import { ref } from 'vue'

import VCodeEditor from '../internal/appearance/sections/code-editor/VCodeEditor.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VCodeEditor ref="inner">
        <template v-for="(_, name) in $slots" #[name]="slotProps">
            <slot :name="name" v-bind="slotProps ?? {}" />
        </template>
    </VCodeEditor>
</template>
