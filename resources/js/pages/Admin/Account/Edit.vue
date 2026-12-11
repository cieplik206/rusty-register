<!-- Ported from resources/views/admin/account/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VTwoFactorSetup from '../../../admin/screens/account/edit/VTwoFactorSetup.vue'
</script>

<template>
    <Head :title="$t('admin::app.account.edit.title')" />

        <v-two-factor-setup />

        <!-- Input Form -->
</template>
