<!-- Ported from resources/views/admin/users/forget-password/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import AdminLogo from '@admin/layouts/AdminLogo.vue'
import GuestLayout from '@admin/layouts/GuestLayout.vue'

defineOptions({ layout: GuestLayout })
</script>

<template>
    <Head :title="$t('admin::app.users.forget-password.create.page-title')" />

        <!-- Page Title -->

        <div class="flex h-screen items-center justify-center">
            <div class="flex flex-col items-center gap-5">
                <AdminLogo class="h-10 w-auto" />
                <div class="box-shadow flex min-w-75 flex-col rounded-md bg-white dark:bg-gray-900">
                    <!-- Forget Password Form -->
                    <AdminForm :action="$route('admin.forget_password.store')" v-slot="{ meta, errors, setValues, setFieldError }">
                        <div class="p-4">
                            <p class="text-xl font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.users.forget-password.create.title') }}
    </p>
                        </div>

                        <div class="border-y p-4 dark:border-gray-800">
                            <!-- Registered Email -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.users.forget-password.create.email') }}
    </FormLabel>
                                <FormControl type="email" class="w-63.5 max-w-full" id="email" name="email" rules="required|email" :value="$old('email')" :label="$t('admin::app.users.forget-password.create.email')" :placeholder="$t('admin::app.users.forget-password.create.email')" />
                                <FormError control-name="email" />
    </FormField>
    </div>

                        <div class="flex items-center justify-between p-4">
                            <!-- Back to Sign In link -->
                            <a
                                class="cursor-pointer text-xs font-semibold leading-6 text-blue-600"
                                :href="$route('admin.session.create')"
                            >
                                {{ $t('admin::app.users.forget-password.create.sign-in-link') }}
    </a>

                            <!-- Form Submit Button -->
                            <button
                                class="cursor-pointer rounded-md border border-blue-700 bg-blue-600 px-3.5 py-1.5 font-semibold text-gray-50">
                                {{ $t('admin::app.users.forget-password.create.submit-btn') }}
    </button>
                        </div>
                    </AdminForm>
                </div>
            </div>
        </div>
</template>
