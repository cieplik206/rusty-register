<!-- Ported from resources/views/admin/sales/rma/custom-fields/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VRmaCustomField from '../../../../../admin/screens/sales/rma/custom-fields/create/VRmaCustomField.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.custom-field.create.create-title')" />

        <!-- Title of the page -->

        <v-rma-custom-field />
</template>
