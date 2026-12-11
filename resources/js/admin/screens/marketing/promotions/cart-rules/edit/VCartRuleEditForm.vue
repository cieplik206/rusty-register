<!-- `v-cart-rule-edit-form`, ported from resources/views/admin/marketing/promotions/cart-rules/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $int, $old, $props } from '@admin/runtime'
import VCartRuleConditionItem from './VCartRuleConditionItem.vue'

export default defineComponent({
    name: 'VCartRuleEditForm',
    components: { VCartRuleConditionItem },

    data() {
        return {
            couponType: ($int(($old('coupon_type') ?? $props().cartRule?.coupon_type))),

            useAutoGeneration: ($int(($old('use_auto_generation') ?? $props().cartRule?.use_auto_generation))),

            conditionType: ($int(($old('condition_type') ?? $props().cartRule?.condition_type))),

            conditions: ((((($props().cartRule !== undefined) && !($props().cartRule == null)) && ($props().cartRule?.conditions !== undefined)) && !($props().cartRule?.conditions == null) ? $props().cartRule?.conditions : [])),

            actionType: `${($old('action_type') ?? $props().cartRule?.action_type)}`,
        }
    },

    watch: {
        couponType(value) {
            this.$emitter.emit('cart-rule.coupon-type-changed', value);
        },

        useAutoGeneration(value) {
            this.$emitter.emit('cart-rule.use-auto-generation-changed', value);
        },
    },

    methods: {
        addCondition() {
            this.conditions.push({
                'attribute': '',
                'operator': '==',
                'value': '',
            });
        },

        removeCondition(condition) {
            let index = this.conditions.indexOf(condition);

            this.conditions.splice(index, 1);
        },

        onSubmit(e) {
            this.$root.onSubmit(e);
        },

        redirectBack(fallbackUrl) {
            this.$root.redirectBack(fallbackUrl);
        }
    },
})
</script>

<template>
                <!-- Body Content  -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left Sub Component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                        <!-- General -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.general') }}
    </p>

                            <!-- Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.name') }}
    </FormLabel>
                                <FormControl type="text" id="name" name="name" rules="required" :value="($old('name') ?? $page.props.cartRule?.name)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.name')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.name')" />
                                <FormError control-name="name" />
    </FormField>
                            <!-- Description -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.description') }}
    </FormLabel>
                                <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="description" name="description" :value="($old('description') ?? $page.props.cartRule?.description)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.description')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.description')" />
                                <FormError control-name="description" />
    </FormField>
                            <!-- Coupon Type -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.coupon-type') }}
    </FormLabel>
                                <FormControl type="select" id="coupon_type" name="coupon_type" rules="required" v-model="couponType" :label="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-type')">
                                    <option
                                        value="0"
                                        v-bind="$attrString(($old('coupon_type') == 0 ? 'selected' : ''))"
                                    >
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.no-coupon') }}
    </option>

                                    <option
                                        value="1"
                                        v-bind="$attrString(($old('coupon_type') == 1 ? 'selected' : ''))"
                                    >
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.specific-coupon') }}
    </option>
                                </FormControl>
                                <FormError control-name="coupon_type" />
    </FormField>
                            <template v-if="parseInt(couponType)">
                                <!-- Auto Generate Coupon -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.auto-generate-coupon') }}
    </FormLabel>
                                    <FormControl type="select" id="use_auto_generation" name="use_auto_generation" rules="required" v-model="useAutoGeneration" :label="$t('admin::app.marketing.promotions.cart-rules.edit.auto-generate-coupon')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.auto-generate-coupon')">
                                        <option
                                            value="0"
                                            v-bind="$attrString(($old('use_auto_generation') == 0 ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.no') }}
    </option>

                                        <option
                                            value="1"
                                            v-bind="$attrString(($old('use_auto_generation') == 1 ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.yes') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="use_auto_generation" />
    </FormField>
                                <!-- Auto-Generate Banner -->
                                <div
                                    v-if="parseInt(useAutoGeneration)"
                                    class="mb-4 overflow-hidden rounded-md bg-linear-to-r from-blue-500 via-violet-500 to-pink-500 p-4 shadow-md"
                                >
                                    <div class="flex flex-wrap items-center justify-between gap-3">
                                        <div class="flex items-center gap-3">
                                            <span class="icon-magic animate-pulse text-3xl text-white"></span>

                                            <div>
                                                <p class="text-sm font-semibold text-white">
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.auto-generate-banner-title') }}
    </p>

                                                <p class="text-xs text-white/80">
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.auto-generate-banner-description') }}
    </p>
                                            </div>
                                        </div>

                                        <button
                                            type="button"
                                            class="rounded-md bg-white px-4 py-2 text-sm font-semibold text-violet-600 shadow-sm transition-all hover:bg-gray-100"
                                            @click="$emitter.emit('cart-rule.generate-coupons.open')"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.generate-here') }}
    </button>
                                    </div>
                                </div>

                                <!-- Coupon Code (Manual) -->
                                <FormField v-if="! parseInt(useAutoGeneration)">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.coupon-code') }}
    </FormLabel>
                                    <FormControl type="text" id="coupon_code" name="coupon_code" rules="required" :value="($old('coupon_code') ?? $page.props.cartRule?.coupon_code)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-code')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.coupon-code')" />
                                    <FormError control-name="coupon_code" />
    </FormField>
                                <!-- Uses Per Coupon -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.uses-per-coupon') }}
    </FormLabel>
                                    <FormControl type="text" id="uses_per_coupon" name="uses_per_coupon" rules="numeric" :value="($old('uses_per_coupon') ?? $page.props.cartRule?.uses_per_coupon)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.uses-per-coupon')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.uses-per-coupon')" />
                                    <FormError control-name="uses_per_coupon" />
    </FormField>
    </template>

                            <!-- Usage Per Customer -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.uses-per-customer') }}
    </FormLabel>
                                <FormControl type="text" id="usage_per_customer" name="usage_per_customer" rules="numeric" :value="($old('usage_per_customer') ?? $page.props.cartRule?.usage_per_customer)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.uses-per-customer')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.uses-per-customer')" />
                                <FormError control-name="usage_per_customer" />
                                <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.uses-per-customer-control-info') }}
    </p>
                            </FormField>
    </div>

                        <!-- Conditions -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="mb-8 flex items-center justify-between gap-4">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.conditions') }}
    </p>

                                <!-- Condition Type -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.condition-type') }}
    </FormLabel>
                                    <FormControl type="select" class="ltr:pr-10 rtl:pl-10" id="condition_type" name="condition_type" v-model="conditionType" :label="$t('admin::app.marketing.promotions.cart-rules.edit.condition-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.condition-type')">
                                        <option value="1">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.all-conditions-true') }}
    </option>

                                        <option value="2">
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.any-conditions-true') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="condition_type" />
    </FormField>
    </div>

                            <!-- Cart Rule Condition Vue Component. -->
                            <v-cart-rule-condition-item
                                v-for='(condition, index) in conditions'
                                :condition="condition"
                                :key="index"
                                :index="index"
                                @onRemoveCondition="removeCondition($event)"
                             />

                            <div
                                class="secondary-button mt-4 max-w-max"
                                @click="addCondition"
                            >
                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.add-condition') }}
    </div>

                        </div>

                        <!-- Action -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <div class="grid gap-1.5">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.actions') }}
    </p>

                                <!-- Action Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.action-type') }}
    </FormLabel>
                                    <FormControl type="select" id="action_type" name="action_type" rules="required" v-model="actionType" :label="$t('admin::app.marketing.promotions.cart-rules.edit.action-type')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.action-type')">
                                        <option
                                            value="by_percent"
                                            v-bind="$attrString(($old('action_type') == 'by_percent' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.percentage-product-price') }}
    </option>

                                        <option
                                            value="by_fixed"
                                            v-bind="$attrString(($old('action_type') == 'by_fixed' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.fixed-amount') }}
    </option>

                                        <option
                                            value="cart_fixed"
                                            v-bind="$attrString(($old('action_type') == 'cart_fixed' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.fixed-amount-whole-cart') }}
    </option>

                                        <option
                                            value="buy_x_get_y"
                                            v-bind="$attrString(($old('action_type') == 'buy_x_get_y' ? 'selected' : ''))"
                                        >
                                            {{ $t('admin::app.marketing.promotions.cart-rules.edit.buy-x-get-y-free') }}
    </option>
                                    </FormControl>
                                    <FormError control-name="action_type" />
                                    <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                        <span v-if="actionType === 'by_percent'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.action-type-info-by-percent') }}</span>
                                        <span v-else-if="actionType === 'by_fixed'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.action-type-info-by-fixed') }}</span>
                                        <span v-else-if="actionType === 'cart_fixed'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.action-type-info-cart-fixed') }}</span>
                                        <span v-else-if="actionType === 'buy_x_get_y'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.action-type-info-buy-x-get-y') }}</span>
                                    </p>
                                </FormField>
                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <div class="w-full">
                                        <!-- Discount Amount (label varies by action type) -->
                                        <FormField>
                                            <FormLabel class="required">
                                                <span v-if="actionType === 'by_percent'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.discount-percent') }}</span>
                                                <span v-else-if="actionType === 'buy_x_get_y'">{{ $t('admin::app.marketing.promotions.cart-rules.edit.free-quantity') }}</span>
                                                <span v-else>{{ $t('admin::app.marketing.promotions.cart-rules.edit.discount-amount') }}</span>
                                            </FormLabel>
                                            <FormControl type="text" id="discount_amount" name="discount_amount" rules="required" :value="($old('discount_amount') ?? $float($page.props.cartRule?.discount_amount))" :label="$t('admin::app.marketing.promotions.cart-rules.edit.discount-amount')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.discount-amount')" />
                                            <FormError control-name="discount_amount" />
    </FormField>
    </div>

                                    <div class="w-full">
                                        <!-- Buy X Quantity (only for buy_x_get_y) -->
                                        <FormField v-if="actionType === 'buy_x_get_y'">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.buy-x-quantity') }}
    </FormLabel>
                                            <FormControl type="text" id="discount_step" name="discount_step" rules="required" :value="($old('discount_step') ?? $page.props.cartRule?.discount_step)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.buy-x-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.buy-x-quantity')" />
                                            <FormError control-name="discount_step" />
    </FormField>
                                        <!-- Max Discounted Quantity (shown for by_percent / by_fixed; not relevant for cart_fixed) -->
                                        <FormField v-else-if="actionType !== 'cart_fixed'">
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.maximum-discounted-quantity') }}
    </FormLabel>
                                            <FormControl type="text" id="discount_quantity" name="discount_quantity" :value="($old('discount_quantity') ?? $page.props.cartRule?.discount_quantity)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.maximum-discounted-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.maximum-discounted-quantity')" />
                                            <FormError control-name="discount_quantity" />
                                            <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.maximum-discounted-quantity-info') }}
    </p>
                                        </FormField>
    </div>
                                </div>

                                <!-- Maximum Eligible Quantity (separate row for buy_x_get_y, since the right slot above is taken by Buy X Quantity) -->
                                <div
                                    class="flex gap-4 max-sm:flex-wrap"
                                    v-if="actionType === 'buy_x_get_y'"
                                >
                                    <div class="w-full">
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.maximum-eligible-quantity') }}
    </FormLabel>
                                            <FormControl type="text" id="discount_quantity" name="discount_quantity" :value="($old('discount_quantity') ?? $page.props.cartRule?.discount_quantity)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.maximum-eligible-quantity')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.maximum-eligible-quantity')" />
                                            <FormError control-name="discount_quantity" />
                                            <p class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.maximum-eligible-quantity-info') }}
    </p>
                                        </FormField>
    </div>
                                </div>

                                <div class="flex gap-4 max-sm:flex-wrap">
                                    <div class="w-full">

                                        <!-- Apply To Shipping -->
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.apply-to-shipping') }}
    </FormLabel>
                                            <FormControl type="select" id="apply_to_shipping" name="apply_to_shipping" :value="$int(($old('apply_to_shipping') ?? $page.props.cartRule?.apply_to_shipping))" :label="$t('admin::app.marketing.promotions.cart-rules.edit.apply-to-shipping')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.apply-to-shipping')" :disabled="actionType == 'cart_fixed' || actionType == 'buy_x_get_y'">
                                                <option
                                                    value="0"
                                                    v-bind="$attrString((!$truthy((($old('apply_to_shipping') ?? $page.props.cartRule?.apply_to_shipping))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.no') }}
    </option>

                                                <option
                                                    value="1"
                                                    v-bind="$attrString(($truthy((($old('apply_to_shipping') ?? $page.props.cartRule?.apply_to_shipping))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.yes') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="apply_to_shipping" />
                                            <p
                                                v-if="actionType === 'cart_fixed' || actionType === 'buy_x_get_y'"
                                                class="mt-1 block text-xs italic leading-5 text-gray-600 dark:text-gray-300"
                                            >
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.apply-to-shipping-disabled-info') }}
    </p>
                                        </FormField>
    </div>

                                    <div class="w-full">

                                        <!-- Free Shipping -->
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.free-shipping') }}
    </FormLabel>
                                            <FormControl type="select" id="free_shipping" name="free_shipping" :value="$int(($old('free_shipping') ?? $page.props.cartRule?.free_shipping))" :label="$t('admin::app.marketing.promotions.cart-rules.edit.free-shipping')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.free-shipping')">
                                                <option
                                                    value="0"
                                                    v-bind="$attrString((!$truthy((($old('free_shipping') ?? $page.props.cartRule?.free_shipping))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.no') }}
    </option>

                                                <option
                                                    value="1"
                                                    v-bind="$attrString(($truthy((($old('free_shipping') ?? $page.props.cartRule?.free_shipping))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.yes') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="free_shipping" />
    </FormField>
    </div>
                                </div>

                                <div class="flex justify-between gap-4 max-sm:flex-wrap">
                                    <div class="w-full">

                                        <!-- End Other Rules -->
                                        <FormField class="mb-0!">
                                            <FormLabel>
                                                {{ $t('admin::app.marketing.promotions.cart-rules.edit.end-of-other-rules') }}
    </FormLabel>
                                            <FormControl type="select" class="w-1/2! max-sm:w-full!" id="end_other_rules" name="end_other_rules" :value="$int(($old('end_other_rules') ?? $page.props.cartRule?.end_other_rules))" :label="$t('admin::app.marketing.promotions.cart-rules.edit.end-of-other-rules')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.end-of-other-rules')">
                                                <option
                                                    value="0"
                                                    v-bind="$attrString((!$truthy((($old('end_other_rules') ?? $page.props.cartRule?.end_other_rules))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.no') }}
    </option>

                                                <option
                                                    value="1"
                                                    v-bind="$attrString(($truthy((($old('end_other_rules') ?? $page.props.cartRule?.end_other_rules))) ? 'selected' : ''))"
                                                >
                                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.yes') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="end_other_rules" />
    </FormField>
    </div>
                                </div>
                            </div>
                        </div>

                    </div>

                    <!-- Right Sub Component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Settings -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.settings') }}
    </p>
                            </template><template #content>
                                <!-- Sort Order -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.priority') }}
    </FormLabel>
                                    <FormControl type="text" id="sort_order" name="sort_order" :value="($old('sort_order') ?? $page.props.cartRule?.sort_order)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.priority')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.priority')" />
                                    <FormError control-name="sort_order" />
    </FormField>

                                <!--Channel-->
                                <div class="mb-2.5">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.channels') }}
    </FormLabel>
                                    <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('channel_', '_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channel_', '_', channel?.id)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.channels')" :checked="$in(channel?.id, (($old('channels') ?? $list($map($page.props.cartRule?.cart_rule_channels, { attribute: 'id' })))))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('channel_', '_', channel?.id)"

                                            >
                                                {{ $core.getChannelName(channel) }}
                                            </label>
                                        </FormField>
    </template>
                                    <FormError control-name="channels[]" />
    </div>

                                <!--Customer Groups -->
                                <div class="mb-2.5">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.customer-groups') }}
    </FormLabel>

                                    <template v-for="(customerGroup, idx1) in $iter($page.props.customerGroups)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                            <FormControl type="checkbox" :id="$cat('customer_group_', '_', customerGroup?.id)" name="customer_groups[]" rules="required" :value="customerGroup?.id" :for="$cat('customer_group_', '_', customerGroup?.id)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.customer-groups')" :checked="$in(customerGroup?.id, (($old('customer_groups') ?? $list($map($page.props.cartRule?.cart_rule_customer_groups, { attribute: 'id' })))))" />
                                            <label
                                                class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                                :for="$cat('customer_group_', '_', customerGroup?.id)"

                                            >
                                                {{ customerGroup?.name }}
                                            </label>

                                        </FormField>
    </template>
                                    <FormError control-name="customer_groups[]" />
    </div>

                                <!-- Status -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.status') }}
    </FormLabel>
                                    <FormControl type="hidden" name="status" value="0" />
                                    <FormControl type="switch" name="status" value="1" :label="$t('admin::app.marketing.promotions.cart-rules.edit.status')" :checked="$truthy($page.props.cartRule?.status)" />
                                    <FormError control-name="status" />
    </FormField>
    </template>

                        </Accordion>

                        <!-- Marketing Time -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.marketing.promotions.cart-rules.edit.marketing-time') }}
    </p>
                            </template><template #content>
                                <!-- Starts From -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.from') }}
    </FormLabel>
                                    <FormControl type="datetime" id="starts_from" name="starts_from" :value="($old('starts_from') ?? $page.props.cartRule?.starts_from)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.from')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.from')" />
                                    <FormError control-name="starts_from" />
    </FormField>
                                <!-- End Till -->
                                <FormField class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.marketing.promotions.cart-rules.edit.to') }}
    </FormLabel>
                                    <FormControl type="datetime" id="ends_till" name="ends_till" :value="($old('ends_till') ?? $page.props.cartRule?.ends_till)" :label="$t('admin::app.marketing.promotions.cart-rules.edit.to')" :placeholder="$t('admin::app.marketing.promotions.cart-rules.edit.to')" />
                                    <FormError control-name="ends_till" />
    </FormField>
    </template>

                        </Accordion>

                    </div>
                </div>
</template>
