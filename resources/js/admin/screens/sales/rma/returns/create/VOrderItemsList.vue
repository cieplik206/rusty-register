<!-- `v-order-items-list`, ported from resources/views/admin/sales/rma/returns/create.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $replace, $route, $storageUrl, $t, $upper } from '@admin/runtime'

export default defineComponent({
    name: 'VOrderItemsList',
    props: ['orderId'],

    data() {
        return {
            isLoading: true,

            isChecked: [],

            orderStatus: '',

            resolutionReason: [],

            rma: [],

            rma_qty: [],

            rma_reason_id: [],

            products: '',

            resolutionType: [],

            notAllowed: false,

            baseImageUrl: `${$storageUrl('')}`,

            returnWindowDays: parseInt(`${$core.getConfigData('sales.rma.setting.default_allow_days')}`),

            imageFiles: [],

            imagePreviews: [],

            allowedFileTypes: ($core.getConfigData('sales.rma.setting.allowed_file_extension')),
        }
    },

    updated() {
        let isValid = this.isChecked.length == this.rma_reason_id.length && this.rma_reason_id.length && this.rma_qty.length;

        this.$emitter.emit('valid-rma', {
            isValid: isValid,
        });
    },

    mounted() {
        this.getOrderItems();
    },

    methods: {
        selectOnlyOne(productId) {
            const wasChecked = this.isChecked[productId] === true;

            for (const key in this.isChecked) {
                if (Object.prototype.hasOwnProperty.call(this.isChecked, key)) {
                    this.isChecked[key] = false;
                    this.rma_qty[key] = null;
                    this.rma_reason_id[key] = null;
                    this.resolutionType[key] = null;
                    this.resolutionReason[key] = null;
                }
            }

            if (! wasChecked) {
                this.isChecked[productId] = true;
                this.resolutionType[productId] = null;
            }
        },

        getProductId(product) {
            return product.type === 'configurable'
                ? product.additional.selected_configurable_option
                : product.product_id;
        },

        getOrderItems(orderId) {
            if (! this.orderId) {
                this.isLoading = false;

                return;
            }

            this.isLoading = true;

            this.$axios.get(`${$route('admin.sales.rma.requests.get_order_items', ':id')}`.replace(':id', this.orderId))
                .then(response => {
                    this.products = response.data;
                })
                .catch(error => {})
                .finally(() => {
                    this.isLoading = false;
                });
        },

        calculateReturnWindow(createdAt, returnDays = null) {
            const days = returnDays ?? this.returnWindowDays;
            const createdDate = new Date(createdAt);
            const returnDate = new Date(createdDate);

            returnDate.setDate(createdDate.getDate() + days);

            const currentDate = new Date();

            if (returnDate < currentDate) {
                this.notAllowed = true;

                return 'Not Allowed';
            }

            return new Intl.DateTimeFormat('en-GB', {
                day: 'numeric',
                month: 'long',
                year: 'numeric'
            }).format(returnDate);
        },

        getResolutionReason(product_id) {
            let resolutionType = this.resolutionType[product_id];

            this.rma_qty[product_id] = null;

            let url = `${$route('admin.sales.rma.requests.get_resolution_reasons', ':resolutionType')}`;

            url = url.replace(':resolutionType', resolutionType);

            if (resolutionType) {
                this.$axios.get(url)
                    .then(response => {
                        if (response.data['0'] == null) {
                            this.resolutionReason[product_id] = null;

                            return;
                        }

                        this.resolutionReason[product_id] = response.data;
                    }).catch(error => {
                        console.log(error);
                    });
            }
        },

        formatTitle(title) {
            if (title.length > 100) {
                return title.slice(0, 100) + '...';
            }

            return title;
        },

        previewImages(event) {
            const allowed = this.allowedFileTypes
                .split(',')
                .map(type => type.trim())
                .filter(Boolean);

            const files = Array.from(event.target.files);

            if (allowed.length && ! files.every(file => allowed.includes(file.type))) {
                this.$emitter.emit('add-flash', {
                    type: 'warning',
                    message: `${$t('admin::app.configuration.index.sales.rma.allowed-file-types', { 'allowed_types': $upper($replace($core.getConfigData('sales.rma.setting.allowed_file_extension'), ['image/', ','], ['', ', '])) })}`
                });

                event.target.value = '';

                return;
            }

            this.imageFiles = files;
            this.imagePreviews = [];

            files.forEach(file => {
                const reader = new FileReader();

                reader.onload = e => {
                    this.imagePreviews.push(e.target.result);
                };

                reader.readAsDataURL(file);
            });
        },

        removeImage(index) {
            this.imageFiles.splice(index, 1);
            this.imagePreviews.splice(index, 1);

            const dataTransfer = new DataTransfer();

            this.imageFiles.forEach(file => {
                dataTransfer.items.add(file);
            });

            this.$refs.imageInput.files = dataTransfer.files;
        },
    },
})
</script>

<template>
                <div v-if="isLoading">
                    <Shimmer name="sales.rma.order-items" />
    </div>

                <div v-else-if="products.length > 0">
                    <FormControl type="hidden" name="order_id" :value="orderId" />
                    <div v-for="product in products">
                        <div class="mb-3 rounded-lg border border-zinc-200 bg-white p-4 shadow-xs transition-all hover:border-zinc-300 dark:border-gray-800 dark:bg-gray-900">
                            <div class="flex gap-4">
                                <!-- Checkbox -->
                                <p>
                                    <div v-if="product.currentQuantity > '0'">
                                        <input
                                            type="checkbox"
                                            :name="'isChecked[' + getProductId(product) + ']'"
                                            :id="'isChecked[' + getProductId(product) + ']'"
                                            class="mt-1 h-4 w-4 cursor-pointer"
                                            :checked="isChecked[getProductId(product)] === true"
                                            @change="selectOnlyOne(getProductId(product))"
                                        />
                                    </div>

                                    <div v-else>
                                        <div class="ltr:ml-3 rtl:mr-3"></div>
                                    </div>

                                    <div v-if="isChecked[getProductId(product)]">
                                        <FormField>
                                            <FormControl type="hidden" name="order_item_id" :label="$t('admin::app.sales.rma.create-rma.quantity')" :placeholder="$t('admin::app.sales.rma.create-rma.quantity')" :value="product.order_item_id" />
    </FormField>
    </div>
                                </p>

                                <!-- Image -->
                                <p>
                                    <template v-if="product.base_image">
                                        <img
                                            class="h-20 w-20 shrink-0 rounded-lg border border-zinc-200 object-cover dark:border-gray-800"
                                            :src="`${baseImageUrl}${product.base_image}`"
                                            :alt="`${product.base_image}`"
                                        />
                                    </template>

                                    <template v-else>
                                        <img
                                            class="h-20 w-20 shrink-0 rounded-lg border border-zinc-200 object-cover dark:border-gray-800"
                                            :src="$asset('images/medium-product-placeholder.webp', 'shop')"
                                            alt="medium-product-placeholder.webp"
                                        >
                                    </template>
                                </p>

                                <!-- Sku, Price, Return Window -->
                                <p class="w-full">
                                    <p class="flex text-sm justify-between">
                                        <template v-if="product.url_key && product.visible_individually">
                                            <a
                                                :href="`${$route('shop.product_or_category.index', ':slug')}`.replace(':slug', product.url_key)"
                                                target='_blank'
                                                class="text-base font-semibold text-blue-600 hover:underline dark:text-blue-400"
                                            >
                                                {{ product.name }}

                                            </a>
                                        </template>
                                        <template v-else>
                                                {{ product.name }}
                                        </template>
                                    </p>

                                    <p class="flex gap-1.5 text-sm">
                                        <span>
                                            {{ $t('admin::app.catalog.products.index.create.sku') }}:
                                        </span>

                                        <span>{{ product.sku }}</span>
                                    </p>

                                    <p class="flex gap-1.5 text-sm">
                                        <span>
                                            {{ $t('admin::app.catalog.attributes.create.price') }}:
                                        </span>

                                        <span>{{ product.formatted_price }}</span>
                                    </p>

                                    <p class="flex gap-1.5 text-sm">
                                        <span>
                                            {{ $t('admin::app.configuration.index.sales.rma.current-order-quantity') }}:
                                        </span>

                                        <span>
                                            {{ product.currentQuantity }}
                                        </span>
                                    </p>

                                    <p
                                        v-if="resolutionType[getProductId(product)] == 'return' && products['0'].order_status != 'pending'"
                                        class="flex gap-1.5 text-sm"
                                    >
                                        <span>
                                            {{ $t('admin::app.sales.rma.all-rma.index.datagrid.return-window') }}:
                                        </span>

                                        <span>
                                            {{ calculateReturnWindow(product.created_at, product.rma_return_period) }}
                                        </span>
                                    </p>
                                </p>
                            </div>

                            <template v-if="! notAllowed">
                                <div
                                    v-if="product.currentQuantity <= '0'"
                                    class="mt-3 flex items-center gap-2 rounded-md border border-red-100 bg-red-50 px-3 py-2 text-sm text-red-600 dark:border-red-900/40 dark:bg-red-900/20"
                                >
                                    <span class="icon-cancel text-lg"></span>

                                    {{ $t('admin::app.configuration.index.sales.rma.product-already-raw') }}
    </div>

                                <div class="flex gap-3">
                                    <!-- Resolution Type for rules product -->
                                    <p class="w-full" v-if="product.rma_return_period">
                                        <div class="mt-4" v-if="isChecked[getProductId(product)] && product.currentQuantity > '0'">
                                            <FormField>
                                                <FormLabel class="required text-sm flex">
                                                    {{ $t('admin::app.configuration.index.sales.rma.resolution-type') }}
    </FormLabel>
                                                <FormControl type="select" name="resolution_type" rules="required" v-model="resolutionType[getProductId(product)]" @change="getResolutionReason(getProductId(product))" :label="$t('admin::app.configuration.index.sales.rma.resolution-type')">
                                                    <option value="">
                                                        {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.select') }}
    </option>

                                                    <option
                                                        v-if="product.qty_invoiced > product.qty_refunded"
                                                        value="return"
                                                    >
                                                        {{ $t('admin::app.configuration.index.sales.rma.return') }}
    </option>

                                                    <option
                                                        v-if="(product.qty_ordered - product.qty_invoiced - (product.qty_canceled ?? 0)) > 0"
                                                        value="cancel_items"
                                                    >
                                                        {{ $t('admin::app.configuration.index.sales.rma.cancel-items') }}
    </option>
                                                </FormControl>
                                                <FormError name="resolution_type" class="flex" />
    </FormField>
    </div>
                                    </p>

                                    <!-- Resolution Type -->
                                    <p class="w-full" v-else>
                                        <div class="mt-4" v-if="isChecked[getProductId(product)] && product.currentQuantity > '0'">
                                            <FormField>
                                                <FormLabel class="required text-sm flex">
                                                    {{ $t('admin::app.configuration.index.sales.rma.resolution-type') }}
    </FormLabel>
                                                <FormControl type="select" name="resolution_type" rules="required" v-model="resolutionType[getProductId(product)]" @change="getResolutionReason(getProductId(product))" :label="$t('admin::app.configuration.index.sales.rma.resolution-type')">
                                                    <option value="">
                                                        {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.select') }}
    </option>

                                                    <option
                                                        v-if="product.qty_invoiced > product.qty_refunded"
                                                        value="return"
                                                    >
                                                        {{ $t('admin::app.configuration.index.sales.rma.return') }}
    </option>

                                                    <option
                                                        v-if="(product.qty_ordered - product.qty_invoiced - (product.qty_canceled ?? 0)) > 0"
                                                        value="cancel_items"
                                                    >
                                                        {{ $t('admin::app.configuration.index.sales.rma.cancel-items') }}
    </option>
                                                </FormControl>
                                                <FormError name="resolution_type" class="flex" />
    </FormField>
    </div>
                                    </p>

                                    <!-- Reasons -->
                                    <p class="mt-4 w-full">
                                        <div
                                            v-if="isChecked[getProductId(product)]
                                                && product.currentQuantity > '0'
                                                && resolutionType[getProductId(product)]
                                                && resolutionReason[getProductId(product)]
                                                && resolutionReason[getProductId(product)].length
                                            "
                                        >
                                            <FormField>
                                                <FormLabel class="required text-sm flex">
                                                    {{ $t('admin::app.sales.rma.create-rma.reason') }}
    </FormLabel>
                                                <FormControl type="select" name="rma_reason_id" v-model="rma_reason_id[getProductId(product)]" rules="required" :label="$t('admin::app.sales.rma.create-rma.reason')">
                                                    <option
                                                        v-for="reason in resolutionReason[getProductId(product)]"
                                                        :value="reason.id"
                                                        :key="reason.id"
                                                    >
                                                        {{ formatTitle(reason.title) }}
                                                    </option>
                                                </FormControl>
                                                <FormError name="rma_reason_id" class="flex" />
    </FormField>
    </div>
                                    </p>
                                </div>

                                <template
                                    v-if="isChecked[getProductId(product)]
                                        && product.currentQuantity > '0'
                                        && resolutionType[getProductId(product)]
                                        && resolutionReason[getProductId(product)]
                                        && resolutionReason[getProductId(product)].length
                                    "
                                >
                                    <template v-if="resolutionType[getProductId(product)] == 'return'">
                                        <div class="flex gap-3">
                                            <!-- RMA Quantity -->
                                            <p class="w-full">
                                                <FormField>
                                                    <FormLabel class="required text-sm flex">
                                                        {{ $t('admin::app.sales.rma.create-rma.quantity') }}
    </FormLabel>
                                                    <FormControl type="text" name="rma_qty" :rules="'min_value:1|required|max_value:' + product.forReturnQuantity" :label="$t('admin::app.sales.rma.create-rma.quantity')" :placeholder="$t('admin::app.sales.rma.create-rma.quantity')" v-model="rma_qty[getProductId(product)]" />
                                                    <FormError name="rma_qty" class="flex" />
    </FormField>
    </p>

                                            <!-- Package Condition -->
                                            <p class="w-full">
                                                <FormField>
                                                    <FormLabel class="text-sm flex">
                                                        {{ $t('admin::app.configuration.index.sales.rma.package-condition') }}
    </FormLabel>
                                                    <FormControl type="select" name="package_condition" v-model="packageCondition" :label="$t('admin::app.configuration.index.sales.rma.package-condition')">
                                                        <option value="">
                                                            {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.select') }}
    </option>

                                                        <option value="open">
                                                            {{ $t('admin::app.configuration.index.sales.rma.open') }}
    </option>

                                                        <option value="packed">
                                                            {{ $t('admin::app.configuration.index.sales.rma.packed') }}
    </option>
                                                    </FormControl>
                                                    <FormError name="package_condition" class="flex" />
    </FormField>
    </p>
                                        </div>
                                    </template>

                                    <template v-else>
                                        <!-- RMA Quantity -->
                                        <FormField>
                                            <FormLabel class="required text-sm flex">
                                                {{ $t('admin::app.sales.rma.create-rma.quantity') }}
    </FormLabel>
                                            <FormControl type="text" name="rma_qty" :rules="'min_value:1|required|max_value:' + product.forCancelQuantity" :label="$t('admin::app.sales.rma.create-rma.quantity')" :placeholder="$t('admin::app.sales.rma.create-rma.quantity')" v-model="rma_qty[getProductId(product)]" />
                                            <FormError name="rma_qty" class="flex" />
    </FormField>
    </template>
                                </template>
                            </template>
                        </div>
                    </div>

                    <div
                        class="gap-5"
                        v-if="isChecked.length == rma_reason_id.length && rma_reason_id.length && rma_qty.length"
                    >
                        <!-- Additionally -->
                        <template v-for="(attribute, idx1) in $values($page.props.customAttributes)" :key="idx1">
    <FormField>
                                <FormLabel class="flex text-sm mt-4">
                                    {{ attribute?.label }} <template v-if="attribute?.is_required == '1'"><span class="required"></span></template>
    </FormLabel>
                                <template v-if="attribute?.is_required == '1'">
    </template><template v-else-if="attribute?.is_required == '0'">
    </template>
                                                                <template v-if="attribute?.type == 'text'">
    <FormControl type="text" :name="$cat('customAttributes[', attribute?.id, ']')" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :value="$old($str(attribute?.id))" :label="attribute?.label" :placeholder="attribute?.label" />
                                        <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />
                                    </template><template v-else-if="attribute?.type == 'textarea'">
    <FormControl type="textarea" :name="$cat('customAttributes[', attribute?.id, ']')" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :value="$old($str(attribute?.id))" :label="attribute?.label" :placeholder="attribute?.label" rows="12" />
                                        <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />
                                    </template><template v-else-if="attribute?.type == 'date'">
    <FormControl type="date" :name="$cat('customAttributes[', attribute?.id, ']')" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :value="$old($str(attribute?.id))" :label="attribute?.label" :placeholder="attribute?.label" />
                                        <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />

                                    </template><template v-else-if="attribute?.type == 'select'">
    <FormControl type="select" :name="$cat('customAttributes[', attribute?.id, ']')" :id="attribute?.id" class="cursor-pointer" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :value="$old($str(attribute?.id))" :label="attribute?.label">
                                            <!-- Here! All Needed types are defined -->
                                            <template v-for="(option, idx2) in $values(((((attribute !== undefined) && !(attribute == null)) && (attribute?.options !== undefined)) && !(attribute?.options == null) ? attribute?.options : []))" :key="idx2">
    <option
                                                    :value="option?.value"
                                                >
                                                    {{ option?.name }}
                                                </option>
                                            </template>
    </FormControl>
                                        <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />

                                    </template><template v-else-if="attribute?.type == 'multiselect'">
    <FormControl type="multiselect" :name="$cat('customAttributes[', attribute?.id, ']')" :id="attribute?.id" class="cursor-pointer" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :value="$old($str(attribute?.id))" :label="attribute?.label">
                                            <!-- Here! All Needed types are defined -->
                                            <template v-for="(option, idx2) in $values(((((attribute !== undefined) && !(attribute == null)) && (attribute?.options !== undefined)) && !(attribute?.options == null) ? attribute?.options : []))" :key="idx2">
    <option
                                                    :value="option?.value"
                                                >
                                                    {{ option?.name }}
                                                </option>
                                            </template>
    </FormControl>
                                        <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />

                                    </template><template v-else-if="attribute?.type == 'checkbox'">
    <template v-for="(option, idx2) in $values(((((attribute !== undefined) && !(attribute == null)) && (attribute?.options !== undefined)) && !(attribute?.options == null) ? attribute?.options : []))" :key="idx2">
    <FormField class="flex gap-2.5 items-center mb-2! select-none">
                                                <FormControl type="checkbox" :id="attribute?.id" :name="$cat('customAttributes[', attribute?.id, ']')" :value="option?.value" :for="attribute?.id" />
                                                <label
                                                    class="text-xs text-gray-600 dark:text-gray-300 font-medium cursor-pointer"
                                                    :for="option?.name"
                                                >
                                                    {{ option?.name }}
                                                </label>
                                            </FormField>
                                            <FormError class="flex" :control-name="$cat('customAttributes[', attribute?.id, ']')" />
    </template>

                                    </template><template v-else-if="attribute?.type == 'radio'">
    <template v-for="([key, option], idx2) in $entries(((((attribute !== undefined) && !(attribute == null)) && (attribute?.options !== undefined)) && !(attribute?.options == null) ? attribute?.options : []))" :key="idx2">
    <div class="flex items-center gap-2.5">
                                                <FormField class="mb-0!">
                                                    <FormControl type="radio" :name="$cat('customAttributes[', attribute?.id, ']')" :id="$cat(attribute?.id, '_', key)" :value="option?.value" :rules="((attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) !== undefined ? (attribute?.is_required == '1' ? ('required') : (attribute?.is_required == '0' ? ('') : $page.props.attributeRules)) : attribute?.is_required)" :for="$cat(attribute?.id, '_', key)" />
                                                    <label
                                                        class="text-xs text-gray-600 dark:text-gray-300 font-medium cursor-pointer"
                                                        :for="`${attribute?.id}_${key}`"
                                                    >
                                                        {{ option?.name }}
                                                    </label>
                                                </FormField>
    </div>
                                        </template>
                                        <FormError :control-name="$cat('customAttributes[', attribute?.id, ']')" />
                                </template>
    </FormField>
    </template>
                        <!-- Additional information -->
                        <FormField>
                            <FormLabel class="text-sm flex">
                                {{ $t('admin::app.sales.rma.all-rma.view.additional-information') }}
    </FormLabel>
                            <FormControl type="textarea" name="information" id="information" :label="$t('admin::app.sales.rma.all-rma.view.additional-information')" :placeholder="$t('admin::app.sales.rma.all-rma.view.additional-information')" rows="4" maxlength="250" />
                            <FormError control-name="information" class="flex" />
    </FormField>
                        <!-- Images -->
                        <FormField class="mt-4">
                            <FormLabel class="text-sm flex text-gray-700 dark:text-gray-300">
                                {{ $t('admin::app.catalog.products.edit.images.title') }}
    </FormLabel>
                            <!-- Preview -->
                            <div
                                v-if="imagePreviews.length"
                                class="my-4 flex flex-wrap gap-3"
                            >
                                <div
                                    v-for="(image, index) in imagePreviews"
                                    :key="index"
                                    class="relative group h-24 w-24 shrink-0"
                                >
                                    <!-- Image -->
                                    <img
                                        :src="image"
                                        class="w-full h-full object-cover rounded-lg border border-gray-200 dark:border-gray-700 shadow-xs"
                                    />

                                    <!-- Remove button -->
                                    <button
                                        type="button"
                                        class="absolute -top-2 -right-2 w-6 h-6 flex items-center justify-center opacity-0 group-hover:opacity-100 transition"
                                        @click="removeImage(index)"
                                    >
                                        <i class="icon-close cursor-pointer rounded-full text-2xl text-white bg-gray-950"></i>
                                    </button>
                                </div>
                            </div>

                            <!-- Upload box -->
                            <label class="flex items-center justify-center w-full px-4 py-3 border-2 border-dashed border-gray-300 dark:border-gray-700 rounded-lg cursor-pointer bg-gray-50 dark:bg-gray-900 hover:bg-gray-100 dark:hover:bg-gray-800 text-gray-600 dark:text-gray-300 transition">
                                <span class="gap-2 flex items-center">
                                    <span class="icon-image text-xl"></span>

                                    <span class="font-medium text-base">
                                        {{ $t('admin::app.catalog.products.edit.images.title') }}
    </span>
                                </span>

                                <input
                                    type="file"
                                    name="images[]"
                                    multiple
                                    :accept="$core.getConfigData('sales.rma.setting.allowed_file_extension')"
                                    class="hidden"
                                    @change="previewImages"
                                    ref="imageInput"
                                />
                            </label>

                            <FormError control-name="images[]" class="flex" />
    </FormField>
    </div>
                </div>

                <div v-else>
                    {{ $t('admin::app.sales.rma.create-rma.rma-not-available-quotes') }}
    </div>
</template>
