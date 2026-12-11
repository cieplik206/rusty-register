<!-- Ported from resources/views/admin/catalog/products/edit/types/configurable.html -->
<script setup lang="ts">
import VProductVariations from './VProductVariations.vue'
import { useFormErrors } from 'vee-validate'

const errors = useFormErrors()
</script>

<template>
    <v-product-variations :errors="errors" />

        <!-- Variations Template -->

        <!-- Variations Mass Action Template -->

        <!-- Variation Item Template -->
</template>
