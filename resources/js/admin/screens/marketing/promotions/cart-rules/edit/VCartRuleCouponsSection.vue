<!-- `v-cart-rule-coupons-section`, ported from resources/views/admin/marketing/promotions/cart-rules/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VCartRuleCouponsSection',
    data() {
        return {
            couponType: ((((($props().cartRule !== undefined) && !($props().cartRule == null)) && ($props().cartRule?.coupon_type !== undefined)) && !($props().cartRule?.coupon_type == null) ? $props().cartRule?.coupon_type : 0)),

            useAutoGeneration: ((((($props().cartRule !== undefined) && !($props().cartRule == null)) && ($props().cartRule?.use_auto_generation !== undefined)) && !($props().cartRule?.use_auto_generation == null) ? $props().cartRule?.use_auto_generation : 0)),

            coupon_format: {
                code_length: 12,

                code_format: 'alphanumeric',

                coupon_qty: '',

                code_prefix: '',

                code_suffix: '',
            },
        };
    },

    mounted() {
        this.$emitter.on('cart-rule.coupon-type-changed', (value) => {
            this.couponType = value;
        });

        this.$emitter.on('cart-rule.use-auto-generation-changed', (value) => {
            this.useAutoGeneration = value;
        });

        this.$emitter.on('cart-rule.generate-coupons.open', () => {
            this.$refs.generateCouponsModal?.open();
        });
    },

    methods: {
        generateCoupons(params, { resetForm, setErrors }) {
            this.$axios.post(`${$route('admin.marketing.promotions.cart_rules.coupons.store', $props().cartRule?.id)}`, params)
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    resetForm();

                    this.$refs.generateCouponsModal.close();

                    this.$refs.datagrid.get();

                    this.$nextTick(() => {
                        this.$el.scrollIntoView({ behavior: 'smooth', block: 'start' });
                    });
                })
                .catch((error) => {
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },
    },
})
</script>

<template>
                <div
                    class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900"
                    v-if="parseInt(couponType) && parseInt(useAutoGeneration)"
                >
                    <div class="mb-4 flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.generated-coupons') }}
    </p>

                        <div class="flex items-center gap-x-2.5">
                            <DataTableExport :src="$route('admin.marketing.promotions.cart_rules.coupons.index', $page.props.cartRule?.id)" />
                            <button
                                type="button"
                                class="primary-button"
                                @click="$refs.generateCouponsModal.toggle()"
                            >
                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.generate-coupons') }}
    </button>
                        </div>
                    </div>

                    <DataTable :src="$route('admin.marketing.promotions.cart_rules.coupons.index', $page.props.cartRule?.id)" ref="datagrid" />
                    <!-- Generate Coupons Modal -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form @submit="handleSubmit($event, generateCoupons)">
                            <Dialog ref="generateCouponsModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.generate-coupons') }}
    </p>
                                </template><template #content>
                                    <div class="flex gap-4 max-sm:flex-wrap">
                                        <!-- Coupon Quantity -->
                                        <FormField class="w-full">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.coupon-qty') }}
    </FormLabel>
                                            <FormControl type="text" id="coupon_qty" name="coupon_qty" rules="required|min_value:1" v-model="coupon_format.coupon_qty" :label="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-qty')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-qty')" />
                                            <FormError control-name="coupon_qty" />
    </FormField>
                                        <!-- Code Length -->
                                        <FormField class="w-full">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.coupon-length') }}
    </FormLabel>
                                            <FormControl type="text" id="code_length" name="code_length" rules="required|min_value:1" v-model="coupon_format.code_length" :label="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-length')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-length')" />
                                            <FormError control-name="code_length" />
    </FormField>
    </div>

                                    <!-- Code Format -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.code-format') }}
    </FormLabel>
                                        <FormControl type="select" id="code_format" class="ltr:pr-10 rtl:pl-10" name="code_format" rules="required" v-model="coupon_format.code_format" :label="$t('admin::app.marketing.promotions.cart-rules.edit.code-format')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.code-format')">
                                            <template v-for="(item, idx1) in $values(['alphanumeric', 'alphabetical', 'numeric'])" :key="idx1">
    <option :value="item">
                                                    {{ $t($cat('admin::app.marketing.promotions.cart-rules.edit.', item)) }}
    </option>
                                            </template>
    </FormControl>
                                        <FormError control-name="code_format" />
    </FormField>
                                    <div class="flex gap-4 max-sm:flex-wrap">
                                        <!-- Code Prefix -->
                                        <FormField class="mb-0! w-full">
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.code-prefix') }}
    </FormLabel>
                                            <FormControl type="text" id="code_prefix" name="code_prefix" v-model="coupon_format.code_prefix" :label="$t('admin::app.marketing.promotions.cart-rules.edit.code-prefix')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.code-prefix')" />
                                            <FormError control-name="code_prefix" />
    </FormField>
                                        <!-- Code Suffix -->
                                        <FormField class="mb-0! w-full">
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.code-suffix') }}
    </FormLabel>
                                            <FormControl type="text" id="code_suffix" name="code_suffix" v-model="coupon_format.code_suffix" :label="$t('admin::app.marketing.promotions.cart-rules.edit.code-suffix')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.code-suffix')" />
                                            <FormError control-name="code_suffix" />
    </FormField>
    </div>
                                </template><template #footer>
                                    <button
                                        type="submit"
                                        class="primary-button"
                                    >
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.generate') }}
    </button>
                                </template>

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
