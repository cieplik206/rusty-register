<!--
    `admin::button`: a button that shows a spinner while `loading`, and ignores clicks meanwhile, so
    a slow request can't be sent twice. Its look is `button-class` (`primary-button`,
    `secondary-button`, `transparent-button`), which the theme defines once.
-->
<script setup lang="ts">
import { ref } from 'vue'

import VButton from '../internal/button/VButton.vue'
import { forwardExpose } from './attrs'

const inner = ref()
defineExpose(forwardExpose(inner))
</script>

<template>
    <VButton ref="inner" />
</template>
