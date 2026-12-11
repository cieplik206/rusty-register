<!-- Ported from resources/views/admin/settings/taxes/rates/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateTaxrate from '../../../../../admin/screens/settings/taxes/rates/create/VCreateTaxrate.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.taxes.rates.create.title')" />

        <AdminForm :action="$route('admin.settings.taxes.rates.store')" v-slot="{ meta, errors, setValues, setFieldError }">
            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.taxes.rates.create.title') }}
    </p>

                <!-- Back Button -->
                <div class="flex items-center gap-x-2.5">
                    <a
                        :href="$route('admin.settings.taxes.rates.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.taxes.rates.create.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.taxes.rates.create.save-btn') }}
    </button>
                </div>
            </div>

            <v-create-taxrate />
        </AdminForm>
</template>
