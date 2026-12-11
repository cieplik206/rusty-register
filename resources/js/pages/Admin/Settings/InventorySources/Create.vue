<!-- Ported from resources/views/admin/settings/inventory-sources/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VSourceAddress from '../../../../admin/screens/settings/inventory-sources/create/VSourceAddress.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.inventory-sources.create.add-title')" />

        <AdminForm :action="$route('admin.settings.inventory_sources.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.inventory-sources.create.add-title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.inventory_sources.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.communications.campaigns.create.back-btn') }}
    </a>

                    <!-- Save Inventory -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.inventory-sources.create.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Full Panel -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.inventory-sources.create.general') }}
    </p>

                        <!-- Code -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.create.code') }}
    </FormLabel>
                            <FormControl type="text" id="code" name="code" rules="required" :value="$old('code')" :label="$t('admin::app.settings.inventory-sources.create.code')" :placeholder="$t('admin::app.settings.inventory-sources.create.code')" />
                            <FormError control-name="code" />
    </FormField>
                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.create.name') }}
    </FormLabel>
                            <FormControl type="text" id="name" name="name" rules="required" :value="$old('name')" :label="$t('admin::app.settings.inventory-sources.create.name')" :placeholder="$t('admin::app.settings.inventory-sources.create.name')" />
                            <FormError control-name="name" />
    </FormField>
                        <!-- Description -->
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.settings.inventory-sources.create.description') }}
    </FormLabel>
                            <FormControl type="textarea" class="mb-0! text-gray-600 dark:text-gray-300" id="description" name="description" :value="$old('description')" :label="$t('admin::app.settings.inventory-sources.create.description')" :placeholder="$t('admin::app.settings.inventory-sources.create.description')" />
                            <FormError control-name="description" />
    </FormField>
    </div>

                    <!-- Contact Information -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.inventory-sources.create.contact-info') }}
    </p>

                        <!-- Contact name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.create.contact-name') }}
    </FormLabel>
                            <FormControl type="text" id="contact_name" name="contact_name" rules="required" :value="$old('contact_name')" :label="$t('admin::app.settings.inventory-sources.create.contact-name')" :placeholder="$t('admin::app.settings.inventory-sources.create.contact-name')" />
                            <FormError control-name="contact_name" />
    </FormField>
                        <!-- Contact Email -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.create.contact-email') }}
    </FormLabel>
                            <FormControl type="email" id="contact_email" name="contact_email" rules="required|email" :value="$old('contact_email')" :label="$t('admin::app.settings.inventory-sources.create.contact-email')" :placeholder="$t('admin::app.settings.inventory-sources.create.contact-email')" />
                            <FormError control-name="contact_email" />
    </FormField>
                        <!-- Contact Number -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.inventory-sources.create.contact-number') }}
    </FormLabel>
                            <FormControl type="text" id="contact_number" name="contact_number" rules="required" :value="$old('contact_number')" :label="$t('admin::app.settings.inventory-sources.create.contact-number')" :placeholder="$t('admin::app.settings.inventory-sources.create.contact-number')" />
                            <FormError control-name="contact_number" />
    </FormField>
                        <!-- Contact fax -->
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.settings.inventory-sources.create.contact-fax') }}
    </FormLabel>
                            <FormControl type="text" id="contact_fax" name="contact_fax" :value="$old('contact_fax')" :label="$t('admin::app.settings.inventory-sources.create.contact-fax')" :placeholder="$t('admin::app.settings.inventory-sources.create.contact-fax')" />
                            <FormError control-name="contact_fax" />
    </FormField>
    </div>

                    <!-- Source Address -->
                    <v-source-address />

                </div>

                <!-- Right Section -->
                <div class="flex w-90 max-w-full flex-col gap-2">

                    <!-- Settings -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.inventory-sources.create.settings') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Latitude -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.create.latitude') }}
    </FormLabel>
                                <FormControl type="text" id="latitude" name="latitude" :value="$old('latitude')" :label="$t('admin::app.settings.inventory-sources.create.latitude')" :placeholder="$t('admin::app.settings.inventory-sources.create.latitude')" />
                                <FormError control-name="latitude" />
    </FormField>
                            <!-- Longitude -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.create.longitude') }}
    </FormLabel>
                                <FormControl type="text" id="longitude" name="longitude" :value="$old('longitude')" :label="$t('admin::app.settings.inventory-sources.create.longitude')" :placeholder="$t('admin::app.settings.inventory-sources.create.longitude')" />
                                <FormError control-name="longitude" />
    </FormField>
                            <!-- Priority -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.create.priority') }}
    </FormLabel>
                                <FormControl type="text" id="priority" name="priority" :value="$old('priority')" :label="$t('admin::app.settings.inventory-sources.create.priority')" :placeholder="$t('admin::app.settings.inventory-sources.create.priority')" />
                                <FormError control-name="priority" />
    </FormField>
                            <!-- Status -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.settings.inventory-sources.create.status') }}
    </FormLabel>
                                <FormControl type="hidden" name="status" value="0" />
                                <FormControl type="switch" name="status" value="1" :label="$t('admin::app.settings.inventory-sources.create.status')" :placeholder="$t('admin::app.settings.inventory-sources.create.status')" :checked="$truthy($old('status'))" />
                                <FormError control-name="status" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
