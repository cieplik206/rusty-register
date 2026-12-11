<!-- `v-two-factor-setup`, ported from resources/views/admin/account/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route, $truthy } from '@admin/runtime'

export default defineComponent({
    name: 'VTwoFactorSetup',
    props: {
        modelValue: {
            type: Boolean,
            default: false,
        },
    },

    data() {
        return {
            qrCodeSvg: '',

            isLoading: false,

            isEnabling: false,

            showBackupCodes: false,

            backupCodes: [],

            originalToggleState: (($truthy($props().user?.two_factor_enabled) ? 'true' : 'false')),

            currentToggleElement: null,
        };
    },

    watch: {
        modelValue(newVal) {
            if (newVal) {
                this.openSetupModal();
            }
        }
    },

    methods: {
        /**
         * Reset the setup modal on closing, putting the toggle back when two-factor was not enabled.
         */
        setupModalClose() {
            if (
                this.currentToggleElement
                && ! this.originalToggleState
            ) {
                this.currentToggleElement.checked = this.originalToggleState;
            }

            this.showBackupCodes = false;

            this.backupCodes = [];

            this.qrCodeSvg = '';

            this.isEnabling = false;

            this.$emit('update:modelValue', false);
        },

        /**
         * Enable two-factor authentication with the submitted code and show the backup codes.
         */
        enableTwoFactor(params, { setErrors }) {
            if (this.isEnabling) {
                return;
            }

            this.isEnabling = true;

            let formData = new FormData(this.$refs.enableForm);

            this.$axios.post(`${$route('admin.two_factor.enable')}`, formData)
                .then(response => {
                    this.backupCodes = response.data.backup_codes ?? [];

                    this.showBackupCodes = true;

                    this.originalToggleState = true;

                    this.$emitter.emit('add-flash', {
                        type: 'success',
                        message: response.data.message
                    });
                })
                .catch(error => {
                    if (error.response?.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                })
                .finally(() => {
                    this.isEnabling = false;
                });
        },

        /**
         * Download the backup codes as a text file.
         */
        downloadBackupCodes() {
            let blob = new Blob([this.backupCodes.join("\n")], { type: 'text/plain' });

            let url = URL.createObjectURL(blob);

            let link = document.createElement('a');

            link.href = url;

            link.download = 'two-factor-backup-codes.txt';

            document.body.appendChild(link);

            link.click();

            document.body.removeChild(link);

            URL.revokeObjectURL(url);
        },

        /**
         * Open the setup when the toggle is switched on, or disable two-factor when it is switched off.
         */
        handleToggleChange(event) {
            this.currentToggleElement = event.target;

            if (event.target.checked) {
                this.openSetupModal();
            } else {
                this.disableTwoFactor();
            }
        },

        /**
         * Disable two-factor authentication, putting the toggle back if the request fails.
         */
        disableTwoFactor() {
            this.$axios.post(`${$route('admin.two_factor.disable')}`)
                .then(response => {
                    this.originalToggleState = false;

                    this.$emitter.emit('add-flash', {
                        type: 'success',
                        message: response.data?.message
                    });
                })
                .catch(error => {
                    this.$emitter.emit('add-flash', {
                        type: 'error',
                        message: error.response?.data?.message
                    });

                    if (this.currentToggleElement) {
                        this.currentToggleElement.checked = this.originalToggleState;
                    }
                });
        },

        /**
         * Open the setup modal and load the QR code to scan.
         */
        openSetupModal() {
            this.$refs.twoFactorSetupModal.open();

            this.isLoading = true;

            this.$axios.get(`${$route('admin.two_factor.setup')}`)
                .then(response => {
                    this.qrCodeSvg = response.data.qrCodeSvg;
                })
                .catch(error => {
                    this.$emitter.emit('add-flash', {
                        type: 'error',
                        message: error.response?.data?.message
                    });

                    if (this.currentToggleElement) {
                        this.currentToggleElement.checked = this.originalToggleState;
                    }
                })
                .finally(() => {
                    this.isLoading = false;
                });
        },

        /**
         * Mark two-factor as enabled and close the setup modal.
         */
        onTwoFactorEnabled() {
            this.originalToggleState = true;

            this.$refs.twoFactorSetupModal.close();
        },
    }
})
</script>

<template>
                <AdminForm :action="$route('admin.account.update')" enctype="multipart/form-data" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.account.edit.title') }}
    </p>

                        <div class="flex items-center gap-x-2.5">
                            <!-- Back Button -->
                            <a
                                :href="$route('admin.dashboard.index')"
                                class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                            >
                                {{ $t('admin::app.account.edit.back-btn') }}
    </a>

                            <!-- Save Button -->
                            <div class="flex items-center gap-x-2.5">
                                <button
                                    type="submit"
                                    class="primary-button"
                                >
                                    {{ $t('admin::app.account.edit.save-btn') }}
    </button>
                            </div>
                        </div>
                    </div>

                    <!-- Full Panel -->
                    <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                        <!-- Left sub Component -->
                        <div class="flex flex-1 flex-col gap-2">
                            <!-- General -->
                            <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.account.edit.general') }}
    </p>

                                <!-- Image -->
                                <FormField>
                                    <MediaImages name="image" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="image_meta" enable-seo="true" :uploaded-images="$page.props.userUploadedImages" />
    </FormField>
                                <p class="mb-4 text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.account.edit.upload-image-info') }}
    </p>

                                <!-- Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.account.edit.name') }}
    </FormLabel>
                                    <FormControl type="text" name="name" rules="required" :value="($truthy($old('name')) ? $old('name') : $page.props.user?.name)" :label="$t('admin::app.account.edit.name')" :placeholder="$t('admin::app.account.edit.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Email -->
                                <FormField class="mb-0!">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.account.edit.email') }}
    </FormLabel>
                                    <FormControl type="email" name="email" id="email" rules="required" :value="($truthy($old('email')) ? $old('email') : $page.props.user?.email)" :label="$t('admin::app.account.edit.email')" />
                                    <FormError control-name="email" />
    </FormField>
    </div>
                        </div>

                        <!-- Right sub-component -->
                        <div class="flex w-90 max-w-full flex-col gap-2 max-md:w-full">
                            <Accordion><template #header>
                                    <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.account.edit.change-password') }}
    </p>
                                </template><template #content>
                                    <!-- Current Password -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.account.edit.current-password') }}
    </FormLabel>
                                        <FormControl type="password" name="current_password" rules="required|min:6" :label="$t('admin::app.account.edit.current-password')" :placeholder="$t('admin::app.account.edit.current-password')" />
                                        <FormError control-name="current_password" />
    </FormField>
                                    <!-- Password -->
                                    <FormField>
                                        <FormLabel>
                                            {{ $t('admin::app.account.edit.password') }}
    </FormLabel>
                                        <FormControl type="password" name="password" rules="min:6" :placeholder="$t('admin::app.account.edit.password')" ref="password" />
                                        <FormError control-name="password" />
    </FormField>
                                    <!-- Confirm Password -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.account.edit.confirm-password') }}
    </FormLabel>
                                        <FormControl type="password" name="password_confirmation" rules="confirmed:@password" :label="$t('admin::app.account.edit.confirm-password')" :placeholder="$t('admin::app.account.edit.confirm-password')" />
                                        <FormError control-name="password_confirmation" />
    </FormField>
                                </template>

                                <!-- Change Account Password -->

                            </Accordion>
                            <div class="flex w-90 max-w-full flex-col gap-2 max-md:w-full">
                                <Accordion><template #header>
                                        <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.account.setup.title') }}
    </p>
                                    </template><template #content>
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.account.setup.enable') }}
    </FormLabel>
                                            <FormControl type="switch" name="two_factor_auth_enable" :value="1" :checked="($truthy($page.props.user?.two_factor_enabled) ? true : false)" @change="handleToggleChange($event)" />
                                            <FormError control-name="two_factor_auth_enable" />
    </FormField>
    </template>

                                </Accordion>
    </div>
                        </div>
                    </div>
                </AdminForm>
                <div>
                    <Dialog ref="twoFactorSetupModal" @toggle="setupModalClose()"><template #header>
                            <p class="text-lg font-bold text-gray-800 dark:text-white">
                                {{ $t('admin::app.account.setup.title') }}
    </p>
                        </template><template #content>
                            <div class="flex flex-col items-center gap-4">
                                <!-- Loading State -->
                                <div
                                    class="flex flex-col items-center"
                                    v-if="isLoading"
                                >
                                    <div class="animate-spin rounded-full h-8 w-8 border-b-2 border-blue-600"></div>
                                </div>

                                <!-- Backup Codes State -->
                                <div
                                    class="w-full"
                                    v-else-if="showBackupCodes"
                                >
                                    <p class="text-center text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.account.setup.backup-codes-title') }}
    </p>

                                    <p class="mt-1 text-center text-sm text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.account.setup.backup-codes-subtitle') }}
    </p>

                                    <div class="mt-4 grid grid-cols-2 gap-2 rounded-md border bg-gray-50 p-4 dark:border-gray-800 dark:bg-gray-950">
                                        <p
                                            class="text-center font-mono text-sm font-semibold tracking-widest text-gray-800 dark:text-gray-100"
                                            v-for="code in backupCodes"
                                            :key="code"
                                        >
                                            {{ code }}
                                        </p>
                                    </div>

                                    <div class="mt-3 rounded-md border border-amber-200 bg-amber-50 p-3 dark:border-amber-900 dark:bg-amber-950">
                                        <p class="text-xs font-medium text-amber-700 dark:text-amber-400">
                                            {{ $t('admin::app.account.setup.backup-codes-warning') }}
    </p>
                                    </div>

                                    <div class="mt-4 flex justify-end gap-4">
                                        <button
                                            type="button"
                                            class="primary-button"
                                            @click="downloadBackupCodes"
                                        >
                                            {{ $t('admin::app.export.download') }}
    </button>
                                    </div>
                                </div>

                                <!-- QR Code & Verification State -->
                                <div
                                    class="w-full"
                                    v-else
                                >
                                    <p class="text-center text-sm text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.account.setup.scan-qr') }}
    </p>

                                    <div
                                        class="mt-4 flex justify-center"
                                        v-if="qrCodeSvg"
                                    >
                                        <div v-html="qrCodeSvg"></div>
                                    </div>

                                    <AdminForm v-slot="{ handleSubmit }" as="div" class="mt-4 w-full">
                                        <form
                                            ref="enableForm"
                                            @submit="handleSubmit($event, enableTwoFactor)"
                                        >
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.account.setup.code-label') }}
    </FormLabel>
                                                <FormControl type="text" class="w-full" id="code" name="code" rules="required|numeric|digits:6" :label="$t('admin::app.account.setup.code-label')" :placeholder="$t('admin::app.account.setup.code-placeholder')" />
                                                <FormError control-name="code" />
    </FormField>
                                            <div class="mt-4 flex justify-end gap-4">
                                                <button
                                                    type="submit"
                                                    class="primary-button"
                                                    :class="{ 'pointer-events-none opacity-75': isEnabling }"
                                                    :disabled="isEnabling"
                                                    :aria-label="$t('admin::app.account.setup.verify-enable')"
                                                >
                                                    <span
                                                        class="h-4 w-4 animate-spin rounded-full border-2 border-white border-b-transparent"
                                                        v-if="isEnabling"
                                                    ></span>

                                                    <span v-else>
                                                        {{ $t('admin::app.account.setup.verify-enable') }}
    </span>
                                                </button>
                                            </div>
                                        </form>
                                    </AdminForm>
    </div>
                            </div>
                        </template>

                    </Dialog>
    </div>
</template>
