<!-- Ported from resources/views/admin/catalog/products/edit/types/bundle.html -->
<script setup lang="ts">
import VBundleOptions from './VBundleOptions.vue'
import { useFormErrors } from 'vee-validate'

const errors = useFormErrors()
</script>

<template>
    <v-bundle-options :errors="errors" />
</template>
