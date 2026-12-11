<!-- `v-admin-rma-view`, ported from resources/views/admin/sales/rma/returns/view.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $props, $replace, $route, $t, $upper } from '@admin/runtime'

export default defineComponent({
    name: 'VAdminRmaView',
    data() {
        return {
            error: false,
            closeRmaChecked: false,
            messages: [],
            message: '',
            isSent: false,
            rma: ($props().rma),
            limit: 5,
            messagePath: '',
            attachmentName: '',
            getAttachmentExtension: '',
            allowedFileTypes: ($core.getConfigData('sales.rma.setting.allowed_file_extension')),
            rmaStatus: `${$props().selectedStatus}`,
        };
    },

    mounted() {
        this.getMessage();
    },

    computed: {
        /**
         * The file types a message attachment may have.
         */
        allowedFileTypesArray() {
           return this.allowedFileTypes
                .split(",")
                .map(type => type.trim())
                .filter(Boolean);
        }
    },

    methods: {
        /**
         * Update the status of this request once the admin has confirmed.
         */
        updateRMStatus(params, { resetForm, setErrors  }) {
            let messageToShow = `${$t('admin::app.components.modal.confirm.message')}`;

            if (this.rmaStatus == ($props().DefaultRMAStatusEnum?.ITEM_CANCELED)) {
                messageToShow = `${$t('admin::app.sales.rma.all-rma.view.confirm-item-canceled')}`;
            } else if (this.rmaStatus == ($props().DefaultRMAStatusEnum?.RECEIVED_PACKAGE)) {    
                messageToShow = `${$t('admin::app.sales.rma.all-rma.view.confirm-item-refund')}`;
            }

            this.$emitter.emit('open-confirm-modal', {
                message: messageToShow,

                agree: () => {
                    this.$axios.post(`${$route('admin.sales.rma.requests.update_status', $props().rma?.id)}`, {
                        rma_status_id: this.rmaStatus,
                        shipping: params.shipping,
                    })
                    .then((response) => {
                        if (response.data.error) {
                            this.$emitter.emit('add-flash', { type: 'error', message: response.data.error });

                            return;
                        }

                        window.location.reload();
                    })
                    .catch (error => {
                        if (error.response.status === 422) {
                            setErrors(error.response.data.errors);
                        }
                    });
                },
            });
        },

        /**
         * Cancel the item of this request once the admin has confirmed.
         */
        cancelItem() {
            this.$emitter.emit('open-confirm-modal', {
                message: `${$t('admin::app.sales.rma.all-rma.view.confirm-item-canceled')}`,

                agree: () => {
                    this.$axios.post(`${$route('admin.sales.rma.requests.update_status', $props().rma?.id)}`, {
                        rma_status_id: ($props().DefaultRMAStatusEnum?.ITEM_CANCELED),
                    })
                    .then((response) => {
                        if (response.data.error) {
                            this.$emitter.emit('add-flash', { type: 'error', message: response.data.error });

                            return;
                        }

                        window.location.reload();
                    })
                    .catch((error) => {
                        this.$emitter.emit('add-flash', { type: 'error', message: error.response?.data?.error ?? `${$t('admin::app.sales.rma.all-rma.view.failed')}` });
                    });
                },
            });
        },

        /**
         * Refund the item of this request.
         */
        refundItem(params, { setErrors }) {
            this.$axios.post(`${$route('admin.sales.rma.requests.update_status', $props().rma?.id)}`, {
                rma_status_id: ($props().DefaultRMAStatusEnum?.RECEIVED_PACKAGE),
                shipping: params.shipping,
            })
            .then((response) => {
                if (response.data.error) {
                    this.$emitter.emit('add-flash', { type: 'error', message: response.data.error });

                    return;
                }

                window.location.reload();
            })
            .catch((error) => {
                if (error.response?.status === 422) {
                    setErrors(error.response.data.errors);
                } else {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response?.data?.error ?? `${$t('admin::app.sales.rma.all-rma.view.failed')}` });
                }
            });
        },

        /**
         * Load the conversation of this request.
         */
        getMessage() {
            this.$axios.get(`${$route('admin.sales.rma.requests.get_messages')}`, {
                params: {
                    id: this.rma.id,
                    limit: this.limit,
                }
            })
            .then(response => {
                this.messages =  response.data.messages.data;
            }).catch(error => {
            });
        },

        /**
         * Send the message, telling the sender why when it is refused.
         */
        chatSubmit(params, { resetForm, setErrors  }) {
            this.isSent = true;

            let formData = new FormData(this.$refs.adminChatForm);

            const messageInput = formData.get('message');

            const sanitizedMessage = this.sanitizeInput(messageInput);

            formData.set('message', sanitizedMessage);

            this.$axios.post(`${$route('admin.sales.rma.requests.send_message')}`, formData)
                .then((response) => {
                    const attachmentPreview = document.getElementById('attachmentPreview');

                    attachmentPreview.innerHTML = '';

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.getNewMessage();

                    resetForm();

                    this.isSent = false;
                })
                .catch((error) => {
                    this.$emitter.emit('add-flash', { type: 'error', message: error.response?.data?.message ?? error.message });

                    this.isSent = false;
                });
        },

        /**
         * Escape the markup in a message.
         */
        sanitizeInput(input) {
            const tempDiv = document.createElement('div');

            tempDiv.textContent = input;

            return tempDiv.innerHTML;
        },

        /**
         * Open the attachment of a message in the modal.
         */
        viewAttachmentModal(messagePath, attachmentName) {
            this.messagePath = messagePath;

            this.attachmentName = attachmentName ?? '';

            this.getAttachmentExtension = this.attachmentName.split('.').pop().toLowerCase();

            this.$refs.attachmentModal.toggle();
        },

        /**
         * Download the attachment of a message.
         */
        downloadAttachment(messagePath) {
            const link = document.createElement('a');

            link.href = messagePath;

            link.download = this.attachmentName || messagePath.split('/').pop();

            document.body.appendChild(link);
            link.click();
            document.body.removeChild(link);
        },

        /**
         * Load the latest messages of the conversation.
         */
        getNewMessage() {
            this.limit += 5;

            this.getMessage();
        },

        /**
         * Clear the message form.
         */
        resetForm() {
            this.message = '';
        },

        /**
         * Format the date of a message.
         */
        dateFormat(v) {
            let date = new Date(v);

            const day = String(date.getDate()).padStart(2, '0');
            const monthNames = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            const month = monthNames[date.getMonth()];
            const year = date.getFullYear();
            const hours = String(date.getHours()).padStart(2, '0');
            const minutes = String(date.getMinutes()).padStart(2, '0');

            return `${day}-${month}-${year} ${hours}:${minutes}`;
        },

        /**
         * Show the picked attachment, provided its type is allowed.
         */
        handleFileSelect($event) {
            const attachmentPreview = document.getElementById('attachmentPreview');

            attachmentPreview.innerHTML = '';

            const inputElement = event.target;

            const files = event.target.files;

            const fileNames = Array.from(files).map(file => file.name);

            if (this.allowedFileTypesArray.length) {
                const hasAllowedFileType = Array.from(files).every(file =>
                    this.allowedFileTypesArray.includes(file.type)
                );

                if (! hasAllowedFileType) {
                    this.$emitter.emit('add-flash', {
                        type: 'warning',
                        message: `${$t('admin::app.configuration.index.sales.rma.allowed-file-types', { 'allowed_types': $upper($replace($core.getConfigData('sales.rma.setting.allowed_file_extension'), ['image/', ','], ['', ', '])) })}`
                    });

                    event.target.value = '';

                    inputElement.value = '';

                    return;
                }
            }

            const fileParagraph = document.createElement('p');

            fileParagraph.classList.add('attachmentPreview');

            fileParagraph.classList.add('border', 'p-3', 'my-2', 'rounded-md');

            fileParagraph.innerHTML = fileNames;

            const removeButton = document.createElement('button');

            removeButton.classList.add('removeFile');

            removeButton.classList.add('text-blue-600');

            removeButton.textContent = `${$t('admin::app.catalog.products.edit.remove')}`;

            removeButton.style.float = 'right';

            removeButton.addEventListener('click', function() {
                attachmentPreview.innerHTML = '';

                event.target.value = '';

                inputElement.value = '';
            });

            fileParagraph.appendChild(removeButton);

            attachmentPreview.appendChild(fileParagraph);
        },
    }
})
</script>

<template>
                <div class="grid">
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <div class="flex items-center gap-2.5">
                            <p class="text-xl font-bold leading-6 text-gray-800 dark:text-white">
                                {{ $t('admin::app.sales.rma.all-rma.index.datagrid.id') }} {{ $cat('#', $page.props.rma?.id) }}
                            </p>
                        </div>

                        <!-- Back Button -->
                        <div class="flex gap-x-2.5 items-center">
                            <!-- Back Button -->
                            <a
                                :href="$route('admin.sales.rma.requests.index')"
                                class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                            >
                                {{ $t('admin::app.customers.customers.view.back-btn') }}
    </a>
                        </div>
                    </div>
                </div>

                <!-- RMA Details -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left Component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                        <!-- RMA Details -->
                        <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                            <div class="flex justify-between p-4">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.sales.rma.all-rma.view.title') }}
    </p>
                            </div>

                            <div class="grid">
                                <div class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800 pt-0!">
                                    <div class="flex gap-2.5 w-full">
                                        <div class="flex w-full justify-start gap-5">
                                            <div class="flex flex-col gap-y-1.5">
                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.sales.rma.all-rma.view.request-on') }}
    </p>

                                                <template v-if="$truthy($page.props.rma?.package_condition)">
    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.configuration.index.sales.rma.package-condition') }}:
                                                    </p>
                                                </template>
                                                <template v-if="!!$truthy($page.props.rma?.additionalFields)">
    <template v-for="([key, additionalField], idx1) in $entries($page.props.rma?.additionalFields)" :key="idx1">
    <p class="text-gray-600 dark:text-gray-300">
                                                            {{ additionalField?.customField?.label }} :
                                                        </p>
                                                    </template>
    </template>
                                                <template v-if="$truthy($page.props.rma?.information)">
    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.all-rma.view.additional-information') }} :
                                                    </p>
                                                </template>
                                                <template v-if="$truthy(($len($page.props.rma?.images) > 0))">
    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.all-rma.view.images') }}
    </p>
                                                </template>
    </div>
                                        </div>

                                        <div class="flex w-full justify-start gap-5">
                                            <div class="flex flex-col gap-y-1.5">
                                                <p class="text-gray-600 dark:text-gray-300">
                                                    {{ $date($page.props.rma?.created_at)?.format?.('F j, Y, h:i:s A') }}
                                                </p>

                                                <template v-if="$truthy($page.props.rma?.package_condition)">
    <p
                                                        class="text-gray-600 dark:text-gray-300"

                                                    >
                                                        {{ $ucwords($page.props.rma?.package_condition) }}
                                                    </p>
                                                </template>
                                                <template v-if="!!$truthy($page.props.rma?.additionalFields)">
    <template v-for="([key, additionalField], idx1) in $entries($page.props.rma?.additionalFields)" :key="idx1">
    <p
                                                            class="text-gray-600 dark:text-gray-300"

                                                        >
                                                            {{ additionalField?.value }}
                                                        </p>
                                                    </template>
    </template>
                                                <template v-if="$truthy($page.props.rma?.information)">
    <p
                                                        class="text-gray-600 dark:text-gray-300"

                                                    >
                                                        {{ $page.props.rma?.information }}
                                                    </p>
                                                </template>
                                                <template v-if="$truthy(($len($page.props.rma?.images) > 0))">
    <div class="flex justify-start flex-wrap gap-2 min-w-45">
                                                        <template v-for="(image, idx1) in $values($page.props.rma?.images)" :key="idx1">
    <img
                                                                class="w-24 max-w-20 relative h-20 max-h-20 rounded-md"
                                                                :src="$route('admin.sales.rma.requests.image', image?.id)"
                                                            />
                                                        </template>
    </div>
                                                </template>
    </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>

                        <!-- RMA Items -->
                        <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                            <div class="flex justify-between p-4 pb-0!">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                   {{ $t('admin::app.sales.rma.all-rma.view.order-details') }}
    </p>
                            </div>

                            <template v-if="$truthy(($page.props.rma?.item))">
                                <div class="flex gap-2.5">
                                    <div class="p-4">
                                        <template v-if="$truthy(($page.props.rma?.item)?.product?.base_image_url)">
    <img
                                                class="relative h-15 max-h-15 w-full max-w-15 rounded-sm"
                                                :src="($page.props.rma?.item)?.product?.base_image_url"
                                            />
                                        </template><template v-else>
    <div class="relative h-15 max-h-15 w-full max-w-15 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert">
                                                <img :src="$asset('images/product-placeholders/front.svg')">

                                                <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                                    {{ $t('admin::app.sales.invoices.view.product-image') }}
    </p>
                                            </div>
                                        </template>
    </div>

                                    <p class="py-4 wrap-break-word text-base font-semibold text-gray-800 dark:text-white">
                                        {{ ((((((($page.props.rma?.item) !== undefined) && !(($page.props.rma?.item) == null)) && (($page.props.rma?.item)?.product !== undefined)) && !(($page.props.rma?.item)?.product == null)) && (($page.props.rma?.item)?.product?.name !== undefined)) && !(($page.props.rma?.item)?.product?.name == null) ? ($page.props.rma?.item)?.product?.name : ($page.props.rma?.item)?.orderItem?.name) }}
                                    </p>
                                </div>

                                <div class="grid">
                                    <div class="flex justify-between gap-2.5 border-b border-slate-300 px-4 py-6 dark:border-gray-800 pt-0!">
                                        <div class="flex gap-2.5 w-full">
                                            <div class="flex w-full justify-start gap-5">
                                                <div class="flex flex-col gap-y-1.5">
                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.all-rma.view.price') }}
    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.create-rma.quantity') }}:
                                                    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.all-rma.view.resolution-type') }}
    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $t('admin::app.sales.rma.create-rma.reason') }}:
                                                    </p>
                                                </div>
                                            </div>

                                            <div class="flex w-full justify-start gap-5">
                                                <div class="flex flex-col gap-y-1.5">
                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ $core.formatBasePrice(($page.props.rma?.item)?.orderItem?.base_price) }}
                                                    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        {{ ($page.props.rma?.item)?.quantity }}
                                                    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        <template v-if="($page.props.rma?.item)?.['resolution'] == 'return'">                                                        {{ $t('admin::app.configuration.index.sales.rma.return') }}
    </template><template v-else>                                                        {{ $ucwords($replace(($page.props.rma?.item)?.['resolution'], '_', ' ')) }}
                                                        </template>
    </p>

                                                    <p class="text-gray-600 dark:text-gray-300">
                                                        <span class="break-words">{{ ($page.props.rma?.item)?.reason?.title }}</span>
                                                    </p>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>

                                <template v-if="$truthy(($in($page.props.rma?.rma_status_id, [$page.props.DefaultRMAStatusEnum?.ACCEPT, $page.props.DefaultRMAStatusEnum?.AWAITING, $page.props.DefaultRMAStatusEnum?.DISPATCHED_PACKAGE])))">
    <!-- Order Actions -->
                                    <div class="flex flex-wrap items-center justify-between gap-3 border-t border-slate-300 px-4 py-4 dark:border-gray-800">
                                        <div class="flex flex-col gap-0.5">
                                            <p class="text-sm font-semibold text-gray-800 dark:text-white">
                                                {{ $t('admin::app.sales.rma.all-rma.view.order-actions') }}
    </p>

                                            <p class="text-xs text-gray-500 dark:text-gray-400">
                                                {{ $t('admin::app.sales.rma.all-rma.view.item-action-note') }}
    </p>
                                        </div>

                                        <template v-if="$truthy(((($page.props.rma?.item)?.resolution == 'cancel_items')))">
    <button
                                                type="button"
                                                class="primary-button bg-red-600 hover:bg-red-700"
                                                @click="cancelItem"
                                            >
                                                {{ $t('admin::app.sales.rma.all-rma.view.cancel-item') }}
    </button>
                                        </template><template v-else>
    <button
                                                type="button"
                                                class="primary-button"
                                                @click="$refs.refundItemModal.open()"
                                            >
                                                {{ $t('admin::app.sales.rma.all-rma.view.refund-item') }}
    </button>
                                        </template>
    </div>

                                    <template v-if="!$truthy(((($page.props.rma?.item)?.resolution == 'cancel_items')))">
    <!-- Refund Item Modal -->
                                        <Dialog ref="refundItemModal"><template #header>
                                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                                    {{ $t('admin::app.sales.rma.all-rma.view.refund-item') }}
    </p>
                                            </template><template #content>
                                                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                                                    <form @submit="handleSubmit($event, refundItem)">
                                                        <FormField>
                                                            <FormLabel class="required">
                                                                {{ $t('admin::app.sales.refunds.create.refund-shipping') }}
    </FormLabel>
                                                            <FormControl type="text" name="shipping" :rules="$cat('required|min_value:0|max_value:', $str(($number($page.props.rma?.order?.base_shipping_invoiced) - $number($page.props.rma?.order?.base_shipping_refunded))))" :value="($number($page.props.rma?.order?.base_shipping_invoiced) - $number($page.props.rma?.order?.base_shipping_refunded))" :label="$t('admin::app.sales.refunds.create.refund-shipping')" />
                                                            <FormError control-name="shipping" />
    </FormField>
                                                        <div class="mt-4 flex justify-end">
                                                            <button
                                                                type="submit"
                                                                class="primary-button"
                                                            >
                                                                {{ $t('admin::app.sales.rma.all-rma.view.refund-item') }}
    </button>
                                                        </div>
                                                    </form>
                                                </AdminForm>
    </template>

                                        </Dialog>
    </template>
    </template>
    </template>
    </div>

                        <!-- Conversation -->
                        <div class="box-shadow rounded-sm bg-white dark:bg-gray-900">
                            <div class="flex justify-between p-4">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                   {{ $t('admin::app.sales.rma.all-rma.view.conversations') }}
    </p>
                            </div>

                            <div class="flex flex-col-reverse">
                                <div class="border-t border-gray-200 p-4 dark:border-gray-800">
                                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                                        <form
                                            @submit="handleSubmit($event, chatSubmit)"
                                            ref="adminChatForm"
                                        >
                                            <input
                                                type="hidden"
                                                name="order_id"
                                                :value="$page.props.rma?.order_id"
                                            >

                                            <input
                                                type="hidden"
                                                name="is_admin"
                                                value="1"
                                            >

                                            <input
                                                type="hidden"
                                                name="rma_id"
                                                :value="$page.props.rma?.id"
                                            >

                                            <FormField>
                                                <FormLabel class="required flex dark:text-gray-300">
                                                    {{ $t('admin::app.sales.rma.all-rma.view.send-message') }}
    </FormLabel>
                                                <FormControl type="textarea" name="message" id="message" rules="required" :label="$t('admin::app.sales.rma.all-rma.view.enter-message')" :placeholder="$t('admin::app.sales.rma.all-rma.view.enter-message')" />
                                                <div class="flex">
                                                    <FormError control-name="message" class="text-red-500" />
    </div>
                                            </FormField>
                                            <div class="mb-4">
                                                <button
                                                    type="button"
                                                    id="newFileInput"
                                                    class="transparent-button text-sm hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                                                >
                                                    + {{ $t('admin::app.sales.rma.all-rma.view.add-attachments') }}
                                                    <input
                                                        type="file"
                                                        id="file"
                                                        class="opacity-0 absolute w-fit cursor-pointer"
                                                        name="file"
                                                        @change="handleFileSelect($event)"
                                                    />
                                                </button>

                                                <input
                                                    type="hidden"
                                                    name="removed_key"
                                                    id="removed_key"
                                                />

                                                <div id="attachmentPreview"></div>
                                            </div>

                                            <div class="flex justify-end">
                                                <button
                                                    class="primary-button"
                                                    v-if="isSent"
                                                    disabled
                                                >
                                                    <svg
                                                        aria-hidden="true"
                                                        class="w-4 h-4 text-gray-200 animate-spin fill-blue-600"
                                                        viewBox="0 0 100 101"
                                                        fill="none"
                                                        xmlns="http://www.w3.org/2000/svg"
                                                    >
                                                        <path
                                                            d="M100 50.5908C100 78.2051 77.6142 100.591 50 100.591C22.3858 100.591 0 78.2051 0 50.5908C0 22.9766 22.3858 0.59082 50 0.59082C77.6142 0.59082 100 22.9766 100 50.5908ZM9.08144 50.5908C9.08144 73.1895 27.4013 91.5094 50 91.5094C72.5987 91.5094 90.9186 73.1895 90.9186 50.5908C90.9186 27.9921 72.5987 9.67226 50 9.67226C27.4013 9.67226 9.08144 27.9921 9.08144 50.5908Z"
                                                            fill="currentColor"
                                                        />
                                                        <path
                                                            d="M93.9676 39.0409C96.393 38.4038 97.8624 35.9116 97.0079 33.5539C95.2932 28.8227 92.871 24.3692 89.8167 20.348C85.8452 15.1192 80.8826 10.7238 75.2124 7.41289C69.5422 4.10194 63.2754 1.94025 56.7698 1.05124C51.7666 0.367541 46.6976 0.446843 41.7345 1.27873C39.2613 1.69328 37.813 4.19778 38.4501 6.62326C39.0873 9.04874 41.5694 10.4717 44.0505 10.1071C47.8511 9.54855 51.7191 9.52689 55.5402 10.0491C60.8642 10.7766 65.9928 12.5457 70.6331 15.2552C75.2735 17.9648 79.3347 21.5619 82.5849 25.841C84.9175 28.9121 86.7997 32.2913 88.1811 35.8758C89.083 38.2158 91.5421 39.6781 93.9676 39.0409Z"
                                                            fill="currentFill"
                                                        />
                                                    </svg>

                                                    {{ $t('admin::app.sales.rma.all-rma.view.send-message-btn') }}
    </button>

                                                <button
                                                    class="primary-button"
                                                    v-else
                                                >
                                                    {{ $t('admin::app.sales.rma.all-rma.view.send-message-btn') }}
    </button>
                                            </div>
                                        </form>
                                    </AdminForm>
    </div>

                                <!-- Messages List -->
                                <div
                                    class="flex flex-col-reverse overflow-y-auto p-5 bg-gray-50 dark:bg-gray-950"
                                    style="height: 320px;"
                                    @wheel="getNewMessage()"
                                    :class="!messages.length ? 'justify-center items-center' : ''"
                                >
                                        <template v-if="messages.length">
                                            <div
                                                v-for="message in messages"
                                                :class="[
                                                    'mb-3 flex',
                                                    message.is_admin == 1 ? 'justify-end' : 'justify-start'
                                                ]"
                                            >
                                                <div
                                                    :class="[
                                                        'flex items-end gap-2 max-w-4/5',
                                                        message.is_admin == 1 ? 'flex-row-reverse' : 'flex-row'
                                                    ]"
                                                >
                                                    <!-- Avatar -->
                                                    <div class="shrink-0">
                                                        <div
                                                            v-if="message.is_admin == 1"
                                                            class="w-8 h-8 rounded-full bg-blue-600 flex items-center justify-center text-white font-bold"
                                                        >
                                                            <svg xmlns='http://www.w3.org/2000/svg' class='w-5 h-5' fill='none' viewBox='0 0 24 24' stroke='currentColor'><path stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='M12 11c1.657 0 3-1.343 3-3s-1.343-3-3-3-3 1.343-3 3 1.343 3 3 3zm0 2c-2.21 0-6 1.119-6 3.333V19h12v-2.667C18 14.119 14.21 13 12 13z'/></svg>
                                                        </div>

                                                        <div
                                                            v-else
                                                            class="w-8 h-8 rounded-full bg-gray-400 flex items-center justify-center text-white font-bold"
                                                        >
                                                            <svg xmlns='http://www.w3.org/2000/svg' class='w-5 h-5' fill='none' viewBox='0 0 24 24' stroke='currentColor'><path stroke-linecap='round' stroke-linejoin='round' stroke-width='2' d='M5.121 17.804A13.937 13.937 0 0112 15c2.5 0 4.847.655 6.879 1.804M15 11a3 3 0 11-6 0 3 3 0 016 0z'/></svg>
                                                        </div>
                                                    </div>

                                                    <!-- Message Bubble -->
                                                    <div
                                                        :class="[
                                                            'rounded-xl p-3.5 text-left shadow-sm',
                                                            message.is_admin == 1 ? 'bg-blue-50 dark:bg-blue-900/40' : 'bg-white dark:bg-gray-800'
                                                        ]"
                                                        style="word-break: break-word; min-width: 160px;"
                                                    >
                                                        <div class="flex items-center gap-2 mb-1">
                                                            <span class="text-xs font-semibold text-gray-500 dark:text-gray-400">
                                                                {{ $t('admin::app.sales.rma.all-rma.view.by') }}
                                                                <span v-if="message.is_admin == 1">
                                                                    {{ $t('admin::app.sales.rma.all-rma.view.admin') }}
    </span>

                                                                <span v-else>
                                                                    <span>
                                                                        {{ $page.props.rma?.order?.customer_first_name }} {{ $page.props.rma?.order?.customer_last_name }}
                                                                    </span>
                                                                </span>

                                                                {{ $t('admin::app.sales.rma.all-rma.view.on') }}
                                                                <span>{{ dateFormat(message.created_at) }}</span>
                                                            </span>
                                                        </div>

                                                        <div
                                                            class="value text-sm font-medium text-gray-800 dark:text-gray-200"
                                                            style="margin-top:2px; word-break: break-word;"
                                                        >{{ message.message }}</div>

                                                        <div
                                                            v-if="message.attachment"
                                                            class="mt-2"
                                                        >
                                                            <hr class="mb-2"/>

                                                            <a
                                                                @click="viewAttachmentModal(message.attachment_url, message.attachment)"
                                                                class="icon-attribute dark:text-black-300 text-base font-normal cursor-pointer hover:underline"
                                                            >
                                                                <span class="text-base ml-2">
                                                                    {{ message.attachment }}
                                                                </span>
                                                            </a>
                                                        </div>
                                                    </div>
                                                </div>
                                            </div>
                                        </template>

                                        <template v-else>
                                            <div class="flex flex-col items-center justify-center w-full h-full">
                                                <div
                                                    class="icon-sales"
                                                    style="font-size:100px; color:#d7d7d7;"
                                                >
                                                </div>

                                                <p class="flex justify-center text-gray-300 mt-4">{{ $t('admin::app.sales.rma.all-rma.view.no-record') }}</p>
                                            </div>
                                        </template>
                                </div>
                            </div>
                        </div>
                    </div>

                    <!-- Right Component -->
                    <div class="flex w-100 max-w-full flex-col gap-2 max-sm:w-full">
                        <!-- Statuses -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.rma.all-rma.view.status') }}
    </p>
                            </template><template #content>
                                <div class="flex w-full justify-start gap-5">
                                    <div class="flex flex-col gap-2.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.rma.all-rma.view.rma-status') }}
    </p>

                                        <template v-if="$in($page.props.rma?.rma_status_id, [7, 8])">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.rma.all-rma.view.close-rma') }}
    </p>
                                        </template>
    </div>

                                    <div class="flex flex-col gap-2.5">
                                        <!-- RMA Status -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <span
                                                class="label-active py-1 text-xs"
                                                :style="`background: ${$page.props.rma?.status?.color};`"
                                            >
                                                {{ $page.props.rma?.status?.title }}
                                            </span>
                                        </p>

                                        <template v-if="$page.props.rma?.rma_status_id == $page.props.DefaultRMAStatusEnum?.DECLINED">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.rma.all-rma.view.declined-admin') }}
    </p>
                                        </template>
                                        <template v-if="$page.props.rma?.rma_status_id == $page.props.DefaultRMAStatusEnum?.ITEM_CANCELED">
    <p class="text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.sales.rma.all-rma.view.solved-by-admin') }}
    </p>
                                        </template>
    </div>
                                </div>
                            </template>

                        </Accordion>
                        <!-- RMA Status -->
                        <template v-if="$page.props.rma?.rma_status_id != $page.props.DefaultRMAStatusEnum?.RECEIVED_PACKAGE">
    <template v-if="$page.props.rma?.rma_status_id != $page.props.DefaultRMAStatusEnum?.SOLVED">
    <template v-if="$page.props.rma?.rma_status_id != $page.props.DefaultRMAStatusEnum?.DECLINED">
                                    <template v-if="$page.props.rma?.rma_status_id != $page.props.DefaultRMAStatusEnum?.ITEM_CANCELED">
                                        <template v-if="$page.props.rma?.rma_status_id != $page.props.DefaultRMAStatusEnum?.CANCELED">
                                            <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                                                <form @submit="handleSubmit($event, updateRMStatus)">
                                                    <Accordion><template #header>
                                                            <p class="p-3 text-base font-semibold text-gray-600 dark:text-gray-300 required">
                                                                {{ $t('admin::app.sales.rma.all-rma.view.change-status') }}
    </p>
                                                        </template><template #content>

                                                                <!-- RMA Status -->
                                                                <FormField class="mb-2 w-full">
                                                                    <FormControl type="select" name="rma_status_id" rules="required" v-model="rmaStatus" :label="$t('admin::app.sales.rma.all-rma.index.datagrid.rma-status')" id="orderItem">
                                                                        <template v-for="(status, idx1) in $iter($page.props.statusList)" :key="idx1">
    <option :value="status?.id" v-bind="$attrString(($page.props.rma?.rma_status_id == status?.id ? 'selected' : ''))" >
                                                                                {{ status?.title }}
                                                                            </option>
                                                                        </template>
    </FormControl>
                                                                    <FormError control-name="rma_status_id" />
    </FormField>
                                                                <div class="account-action">
                                                                    <button
                                                                        type="submit"
                                                                        class="primary-button"
                                                                    >
                                                                        {{ $t('admin::app.sales.rma.all-rma.view.save-btn') }}
    </button>
                                                                </div>

                                                        </template>

                                                    </Accordion>
    </form>
                                            </AdminForm>
    </template>
    </template>
    </template>
    </template>
    </template>
                        <!-- Reopen RMA Request -->
                        <template v-if="$truthy($page.props.canReopenRma)">
    <Accordion><template #header>
                                    <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.sales.rma.all-rma.view.status-reopen') }}
    </p>
                                </template><template #content>
                                    <div class="grid w-full py-3">
                                        <AdminForm @submit="validateForm" id="check-form" enctype="multipart/form-data" :action="$route('admin.sales.rma.requests.re_open', $page.props.rma?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
                                            <div class="w-full gap-4">
                                                <div class="flex flex-col gap-2.5 mb-4">
                                                    <FormField class="flex gap-2.5 items-center mb-2!">
                                                        <FormControl type="checkbox" id="close_rma" name="close_rma" value="1" for="close_rma" @change="closeRmaChecked = !closeRmaChecked" />
                                                        <label
                                                            class="text-sm text-gray-600 dark:text-gray-300 font-medium cursor-pointer"
                                                            for="close_rma"
                                                        >
                                                            {{ $t('admin::app.sales.rma.all-rma.view.status-reopen') }}
    </label>
                                                    </FormField>
                                                    <button
                                                        type="submit"
                                                        class="primary-button"
                                                        v-if="closeRmaChecked"
                                                    >
                                                        {{ $t('admin::app.sales.rma.all-rma.view.save-btn') }}
    </button>
                                                </div>
                                            </div>
                                        </AdminForm>
    </div>
                                </template>

                            </Accordion>
    </template>
                        <!-- Order Information -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.rma.all-rma.view.order-details') }}
    </p>
                            </template><template #content>
                                <div class="flex w-full justify-start gap-5">
                                    <div class="flex flex-col gap-y-1.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.rma.all-rma.view.order-id') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                           {{ $t('admin::app.sales.rma.all-rma.view.order-total') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.rma.all-rma.view.order-date') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                             {{ $t('admin::app.sales.orders.view.payment-method') }} :
                                        </p>
                                    </div>

                                    <div class="flex flex-col gap-y-1.5">

                                        <!-- Order ID -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <a
                                                :href="$route('admin.sales.orders.view', $page.props.rma?.order_id)"
                                                target="_blank"
                                                class="cursor-pointer text-blue-600 transition-all hover:underline"
                                            >
                                                {{ $cat('#', $page.props.rma?.order_id) }}
                                            </a>
                                        </p>

                                        <!-- Order Grand Total -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $core.formatBasePrice($page.props.rma?.order?.base_grand_total) }}
                                        </p>

                                        <!-- Order Create Date -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $date($page.props.rma?.order?.created_at)?.format?.('F j, Y, h:i:s A') }}
                                        </p>

                                         <!-- Payment Method -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $page.props.rma?.order?.payment?.method_title }}
                                        </p>
                                    </div>
                                </div>
                            </template>

                        </Accordion>
                        <!-- Customer Information -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-600 dark:text-gray-300">
                                     {{ $t('admin::app.sales.rma.all-rma.view.customer-details') }}
    </p>
                            </template><template #content>
                                <div class="flex w-full justify-start gap-5">
                                    <div class="flex flex-col gap-y-1.5">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.sales.rma.all-rma.view.customer') }}
    </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                           {{ $t('admin::app.sales.rma.all-rma.view.customer-email') }}
    </p>
                                    </div>

                                    <div class="flex flex-col gap-y-1.5">
                                        <!-- Customer Info -->
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <template v-if="!$truthy($page.props.rma?.order?.customer_id)">
    <div
                                                    class="text-sm dark:text-gray-300"

                                                >
                                                    {{ $page.props.rma?.order?.customer_first_name }} {{ $page.props.rma?.order?.customer_last_name }}  ({{ $t('admin::app.sales.rma.all-rma.index.datagrid.guest') }})
                                                </div>
                                            </template><template v-else>
    <a :href="$route('admin.customers.customers.view', $page.props.rma?.order?.customer_id)">
                                                    <div
                                                        class="text-sm dark:text-gray-300 hover:underline"

                                                    >
                                                        {{ $page.props.rma?.order?.customer_first_name }} {{ $page.props.rma?.order?.customer_last_name }}
                                                    </div>
                                                </a>
                                            </template>
    </p>

                                        <!-- Customer Email -->
                                        <p
                                            class="text-gray-600 dark:text-gray-300"

                                        >
                                             {{ $page.props.rma?.order?.customer_email }}
                                        </p>
                                    </div>
                                </div>
                            </template>

                        </Accordion>
    </div>
                </div>

                <!-- Attachment Modal -->
                <Dialog ref="attachmentModal"><template #header>
                        <p class="text-lg font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.sales.rma.all-rma.view.attachment') }}
    </p>
                    </template><template #content>

                        <!-- Display Image -->
                        <img
                            v-if="
                                messagePath
                                && (
                                    this.getAttachmentExtension === 'jpg'
                                    || this.getAttachmentExtension === 'jpeg'
                                    || this.getAttachmentExtension === 'png'
                                    || this.getAttachmentExtension === 'gif'
                            )"
                            :src="messagePath"
                            class="min-h-125 min-w-125 max-h-125 max-w-125 rounded-sm m-auto"
                        />

                        <!-- Display PDF -->
                        <embed
                            v-if="
                                messagePath
                                && this.getAttachmentExtension === 'pdf'
                                "
                            :src="messagePath"
                            width="100%" height="500px"
                            type="application/pdf"
                        />

                        <!-- Display Video -->
                        <video
                            v-if="
                                messagePath
                                && (
                                    this.getAttachmentExtension === 'mp4'
                                    || this.getAttachmentExtension === 'webm'
                                    || this.getAttachmentExtension === 'ogg'
                                )"
                            controls
                            class="w-full h-auto max-h-125 rounded-sm m-auto"
                        >
                            <source :src="messagePath" />
                        </video>

                    </template><template #footer>
                        <div class="flex items-center gap-x-2.5">
                            <!-- Save Button -->
                            <button
                                @click="downloadAttachment(messagePath)"
                                class="transparent-button"
                            >
                                {{ $t('admin::app.export.download') }}
    </button>
                        </div>
                    </template>
                    <!-- Modal Header -->

                    <!-- Modal Content -->

                    <!-- Modal Footer -->

                </Dialog>        
</template>
