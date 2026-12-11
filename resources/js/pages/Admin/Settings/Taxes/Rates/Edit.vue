<!-- Ported from resources/views/admin/settings/taxes/rates/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VEditTaxrate from '../../../../../admin/screens/settings/taxes/rates/edit/VEditTaxrate.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.taxes.rates.edit.title')" />

        <!-- Page Title -->

         <!-- Input Form -->
         <AdminForm :action="$route('admin.settings.taxes.rates.update', $page.props.taxRate?.id)" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">
            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.taxes.rates.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.taxes.rates.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.taxes.rates.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.taxes.rates.edit.save-btn') }}
    </button>
                </div>
            </div>

            <v-edit-taxrate />
        </AdminForm>
</template>
