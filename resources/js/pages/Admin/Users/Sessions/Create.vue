<!-- Ported from resources/views/admin/users/sessions/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import GuestLayout from '@admin/layouts/GuestLayout.vue'
import './Create.view.js'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t('admin::app.users.sessions.title')" />

        <!-- Page Title -->

        <div class="flex h-screen items-center justify-center">
            <div class="flex flex-col items-center gap-5">
                <!-- Logo -->
                <template v-if="$truthy(($core.getConfigData('general.design.admin_logo.logo_image')))">
    <img
                        class="h-10 w-27.5"
                        :src="$storageUrl(($core.getConfigData('general.design.admin_logo.logo_image')))"
                        :alt="$config('app.name')"
                    />
                </template><template v-else>
    <img
                        class="w-max"
                        :src="$asset('images/logo.svg')"
                        :alt="$config('app.name')"
                    />
                </template>
                <div class="box-shadow flex min-w-75 flex-col rounded-md bg-white dark:bg-gray-900">
                    <!-- Login Form -->
                    <AdminForm :action="$route('admin.session.store')" v-slot="{ meta, errors, setValues, setFieldError }">
                        <p class="p-4 text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.users.sessions.title') }}
    </p>

                        <div class="border-y p-4 dark:border-gray-800">
                            <!-- Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.sessions.email') }}
    </FormLabel>
                                <FormControl type="email" class="w-63.5 max-w-full" id="email" name="email" rules="required|email" :label="$t('admin::app.users.sessions.email')" :placeholder="$t('admin::app.users.sessions.email')" />
                                <FormError control-name="email" />
    </FormField>
                            <!-- Password -->
                            <FormField class="relative w-full">
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.sessions.password') }}
    </FormLabel>
                                <FormControl type="password" class="w-63.5 max-w-full ltr:pr-10 rtl:pl-10" id="password" name="password" rules="required|min:6" :label="$t('admin::app.users.sessions.password')" :placeholder="$t('admin::app.users.sessions.password')" />
                                <span
                                    class="icon-view absolute top-10.5 -translate-y-2/4 cursor-pointer text-2xl ltr:right-2 rtl:left-2"
                                    onclick="switchVisibility()"
                                    id="visibilityIcon"
                                    role="presentation"
                                    tabindex="0"
                                >
                                </span>

                                <FormError control-name="password" />
    </FormField>
    </div>

                        <div class="flex items-center justify-between p-4">
                            <!-- Forgot Password Link -->
                            <a
                                class="cursor-pointer text-xs font-semibold leading-6 text-blue-600"
                                :href="$route('admin.forget_password.create')"
                            >
                                {{ $t('admin::app.users.sessions.forget-password-link') }}
    </a>

                            <!-- Submit Button -->
                            <button
                                class="cursor-pointer rounded-md border border-blue-700 bg-blue-600 px-3.5 py-1.5 font-semibold text-gray-50"
                                :aria-label="$t('admin::app.users.sessions.submit-btn')"
                            >
                                {{ $t('admin::app.users.sessions.submit-btn') }}
    </button>
                        </div>
                    </AdminForm>
    </div>

                <!-- Powered By -->
                <div class="text-sm font-normal">
                    {{ $t('admin::app.users.sessions.powered-by-description', { 'bagisto': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://bagisto.com/en/\x22>Bagisto</a>', 'webkul': '<a class=\x22text-blue-600 hover:underline\x22 href=\x22https://webkul.com/\x22>Webkul</a>' }) }}
    </div>
            </div>
        </div>
</template>
