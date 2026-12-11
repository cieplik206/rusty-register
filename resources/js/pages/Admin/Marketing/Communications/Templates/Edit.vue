<!-- Ported from resources/views/admin/marketing/communications/templates/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.marketing.communications.templates.edit.title')" />

        <!-- Input Form -->
        <AdminForm :action="$route('admin.marketing.communications.email_templates.update', $page.props.template?.id)" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.marketing.communications.templates.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.marketing.communications.email_templates.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.marketing.communications.templates.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.marketing.communications.templates.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- body content -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left sub-component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!--Content -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <div class="w-full">
                            <!-- Template Textarea -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.communications.templates.create.content') }}
    </FormLabel>
                                <FormControl type="textarea" id="content" name="content" rules="required" :value="($truthy($old('content')) ? $old('content') : $page.props.template?.content)" :label="$t('admin::app.marketing.communications.templates.edit.content')" :placeholder="$t('admin::app.marketing.communications.templates.edit.content')" :tinymce="true" />
                                <FormError control-name="content" />
    </FormField>
    </div>
                    </div>

                </div>

                <!-- Right sub-component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                    <!-- General -->

                    <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                        <Accordion><template #header>
                                <div class="flex items-center justify-between">
                                    <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.marketing.communications.templates.edit.general') }}
    </p>
                                </div>
                            </template><template #content>
                                <div class="mb-2.5 w-full">
                                    <!-- Template Name -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.communications.templates.edit.name') }}
    </FormLabel>
                                        <FormControl type="text" name="name" rules="required" :value="($truthy($old('name')) ? $old('name') : $page.props.template?.name)" :label="$t('admin::app.marketing.communications.templates.edit.name')" :placeholder="$t('admin::app.marketing.communications.templates.edit.name')" />
                                        <FormError control-name="name" />
    </FormField>
                                    <!-- Template Status -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.communications.templates.edit.status') }}
    </FormLabel>

                                        <FormControl type="select" name="status" rules="required" :value="(($truthy($old('status')) ? $old('status') : $page.props.template?.status))" :label="$t('admin::app.marketing.communications.templates.edit.status')">
                                            <template v-for="(state, idx1) in $values(['active', 'inactive', 'draft'])" :key="idx1">
    <option
                                                    :value="state"
                                                >
                                                    {{ $t($cat('admin::app.marketing.communications.templates.edit.', state)) }}
    </option>
                                            </template>
    </FormControl>
                                        <FormError control-name="status" />
    </FormField>
    </div>
                            </template>

                        </Accordion>
    </div>

                </div>
            </div>

        </AdminForm>
</template>
