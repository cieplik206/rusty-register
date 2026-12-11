<!-- Ported from resources/views/admin/catalog/products/edit/types/grouped.html -->
<script setup lang="ts">
import VGroupProducts from './VGroupProducts.vue'
import { useFormErrors } from 'vee-validate'

const errors = useFormErrors()
</script>

<template>
    <v-group-products :errors="errors" />
</template>
