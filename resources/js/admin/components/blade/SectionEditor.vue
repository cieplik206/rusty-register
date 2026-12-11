<!-- `admin::appearance.sections.editor`: the section editor (it brings its own fields). -->
<script setup lang="ts">
import { ref } from 'vue'

import VSectionEditor from '../internal/appearance/sections/editor/VSectionEditor.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VSectionEditor ref="inner" />
</template>
