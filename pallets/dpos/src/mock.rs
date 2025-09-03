use crate::{self as pallet_dpos, BalanceOf, GenesisConfig, ReportNewValidatorSet, ValidatorsToStake};
use frame::runtime::prelude::*;
use frame_support::{
	derive_impl, parameter_types,
	traits::{
		fungible::HoldConsideration, ConstU128, ConstU16, ConstU32, ConstU64, FindAuthor,
		LinearStoragePrice,
	},
};
use sp_core::H256;
use sp_runtime::{
	traits::{BlakeTwo256, IdentityLookup},
	BuildStorage,
};

type Block = frame_system::mocking::MockBlock<Test>;
pub(crate) type Balance = u128;
pub(crate) type AccountId = u64;

// Configure a mock runtime to test the pallet.
#[frame_construct_runtime]
mod runtime {
	/// The main runtime type.
	#[runtime::runtime]
	#[runtime::derive(
		RuntimeCall,
		RuntimeEvent,
		RuntimeError,
		RuntimeOrigin,
		RuntimeFreezeReason,
		RuntimeHoldReason,
		RuntimeSlashReason,
		RuntimeLockId,
		RuntimeTask
	)]
	pub struct Test;

	/// Mandatory system pallet that should always be included in a FRAME runtime.
	#[runtime::pallet_index(0)]
	pub type System = frame_system::Pallet<Runtime>;

	/// Provides the ability to keep track of balances.
	#[runtime::pallet_index(1)]
	pub type Balances = pallet_balances::Pallet<Runtime>;

	/// Your custom pallet.
	#[runtime::pallet_index(2)]
	pub type Dpos = pallet_dpos::Pallet<Runtime>;
}

// Feel free to remove more items from this, as they are the same as
// `frame_system::config_preludes::TestDefaultConfig`. We have only listed the full `type` list here
// for verbosity. Same for `pallet_balances::Config`.
// https://paritytech.github.io/polkadot-sdk/master/frame_support/attr.derive_impl.html
#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
	type BaseCallFilter = frame_support::traits::Everything;
	type BlockWeights = ();
	type BlockLength = ();
	type DbWeight = ();
	type RuntimeOrigin = RuntimeOrigin;
	type RuntimeCall = RuntimeCall;
	type Nonce = u64;
	type Hash = H256;
	type Hashing = BlakeTwo256;
	type AccountId = AccountId;
	type Lookup = IdentityLookup<Self::AccountId>;
	type Block = Block;
	type RuntimeEvent = RuntimeEvent;
	type BlockHashCount = ConstU64<250>;
	type Version = ();
	type PalletInfo = PalletInfo;
	type AccountData = pallet_balances::AccountData<Balance>;
	type OnNewAccount = ();
	type OnKilledAccount = ();
	type SystemWeightInfo = ();
	type SS58Prefix = ConstU16<42>;
	type OnSetCode = ();
	type MaxConsumers = frame_support::traits::ConstU32<16>;
}

#[derive_impl(pallet_balances::config_preludes::TestDefaultConfig)]
impl pallet_balances::Config for Test {
	type Balance = Balance;
	type DustRemoval = ();
	type RuntimeEvent = RuntimeEvent;
	type ExistentialDeposit = ConstU128<1>;
	type AccountStore = System;
	type WeightInfo = ();
	type MaxLocks = ConstU32<10>;
	type MaxReserves = ();
	type ReserveIdentifier = [u8; 8];
	type RuntimeHoldReason = RuntimeHoldReason;
	type FreezeIdentifier = ();
	type MaxFreezes = ConstU32<10>;
}

parameter_types! {
	pub const MaxValidators: u32 = 10;
}

pub struct AlwaysSeven;
impl FindAuthor<AccountId> for AlwaysSeven {
	fn find_author<'a, I>(_: I) -> Option<AccountId>
	where
		I: 'a + IntoIterator<Item = ([u8; 4], &'a [u8])>,
	{
		Some(7)
	}
}

pub struct BlockNumberFromValidators;
impl FindAuthor<AccountId> for BlockNumberFromValidators {
	fn find_author<'a, I>(_: I) -> Option<AccountId>
	where
		I: 'a + IntoIterator<Item = ([u8; 4], &'a [u8])>,
	{
		let mut validators: Vec<(AccountId, BalanceOf<Test>)> = ValidatorsToStake::<Test>::iter().collect();
		validators.sort_by(|a, b| b.1.cmp(&a.1));  // Sort by stake descending
		validators.into_iter()
			.take(1usize)
			.map(|(a,b)| a)
			.next()
	}
}

pub struct DoNothing;
impl ReportNewValidatorSet<AccountId> for DoNothing {
	fn report_new_validator_set(_: Vec<AccountId>) {}
}

parameter_types! {
	/// Fixed cost floor.
	pub const MyBaseDeposit: Balance = 2;
	/// Price per byte of storage.
	pub const MyByteDeposit: Balance = 1;
	pub const MyHoldReason: RuntimeHoldReason = RuntimeHoldReason::Dpos(crate::HoldReason::DposHold);
}

impl pallet_dpos::Config for Test {
	type RuntimeEvent = RuntimeEvent;
	type NativeBalance = Balances;
	type MaxValidators = MaxValidators;
	type FindAuthor = BlockNumberFromValidators;
	type ReportNewValidatorSet = DoNothing;
	type RuntimeHoldReason = RuntimeHoldReason;
	// type Consideration = HoldConsideration<
	// 	AccountId,
	// 	Balances,
	// 	MyHoldReason,
	// 	LinearStoragePrice<MyBaseDeposit, MyByteDeposit, Balance>,
	// >;
	type MaxDelegatorsPerValidator = ConstU32<2>;
	type ValidatorEra = ConstU8<2>;
	type BlockValidatorReward = ConstU128<10>;
	type BlockDelegatorsReward =  ConstU128<20>;
}

pub struct CustomValue<const N: u32>;

impl<const N: u32> Get<u32> for CustomValue<N> {
	fn get() -> u32 {
		N
	}
}

#[derive(Default)]
pub struct ExtBuilder {
	initial_validators: Vec<AccountId>,
}

impl ExtBuilder {
	pub fn add_validators(mut self, validators: Vec<AccountId>) -> Self {
		self.initial_validators.extend(validators);
		self
	}

	pub fn build(self) -> sp_io::TestExternalities {
		let genesis = RuntimeGenesisConfig {
			dpos: GenesisConfig { initial_validators: self.initial_validators },
			..Default::default()
		};
		genesis.build_storage().unwrap().into()
	}
}

pub fn new_test_ext() -> sp_io::TestExternalities {
	// learn how to improve your test setup:
	// https://paritytech.github.io/polkadot-sdk/master/polkadot_sdk_docs/guides/your_first_pallet/index.html
	frame_system::GenesisConfig::<Test>::default().build_storage().unwrap().into()
}

pub fn next_block() {
	let block = System::block_number();
	run_to_block(block + 1);
}

pub fn run_to_block(n: BlockNumberFor<Test>) {
	// This will execute all hooks exposed by all pallets in your runtime.
	System::run_to_block::<AllPalletsWithSystem>(n);
}

